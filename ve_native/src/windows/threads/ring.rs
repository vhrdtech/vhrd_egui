//! Reads frames of a window out of the GPU's memory without holding up the window.
//!
//! `egui_wgpu`'s `CaptureState` makes a buffer for each frame and copies it pixel by pixel in wgpu's callback, which
//! runs where the device is polled: on the window's thread, inside its next submit. Here the window's thread records
//! the copy and submits, a thread of the ring reads the buffers, and they are used again.

use std::ops::ControlFlow;
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, sync_channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;
use std::time::Duration;

use eframe::wgpu;
use egui::{Color32, ColorImage, Context, ScreenshotCallback};

/// The most frames on their way at once.
pub(super) const RING_FRAMES_MAX: usize = 4;

/// How often the device is asked for a frame on its way. Not a wait for it: during a wait wgpu destroys no texture, and
/// the window's thread does that at the end of a frame. Without the question the last frame before a rest would come
/// with the next one the window draws.
const LOOK: Duration = Duration::from_millis(1);

const PIXEL_BYTES: usize = size_of::<Color32>();

/// How the bytes of a pixel lie in the window's texture.
#[derive(Clone, Copy)]
enum Order {
    Rgba,
    Bgra,
}

impl Order {
    fn of(format: wgpu::TextureFormat) -> Option<Self> {
        match format {
            wgpu::TextureFormat::Rgba8Unorm => Some(Self::Rgba),
            wgpu::TextureFormat::Bgra8Unorm => Some(Self::Bgra),
            _ => None,
        }
    }
}

/// The buffers that are free, and how many are not.
#[derive(Default)]
struct Shelf {
    free: Vec<wgpu::Buffer>,
    taken: usize,
}

#[derive(Clone, Default)]
struct Shelves(Arc<Mutex<Shelf>>);

impl Shelves {
    fn lock(&self) -> MutexGuard<'_, Shelf> {
        // nothing in here can be half done
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// How the rows of a frame lie in a buffer.
#[derive(Clone, Copy)]
struct Layout {
    width: usize,
    height: usize,
    /// From one row to the next, as wgpu aligns them.
    row_bytes: u32,
    order: Order,
}

impl Layout {
    fn of(texture: &wgpu::Texture, order: Order) -> Self {
        let row = texture.width() * PIXEL_BYTES as u32;
        Self {
            width: texture.width() as usize,
            height: texture.height() as usize,
            row_bytes: row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT),
            order,
        }
    }

    fn bytes(&self) -> u64 {
        u64::from(self.row_bytes) * self.height as u64
    }

    fn image(&self, bytes: &[u8]) -> ColorImage {
        let mut pixels = Vec::with_capacity(self.width * self.height);
        for row in bytes.chunks_exact(self.row_bytes as usize) {
            let (row, _) = row.as_chunks::<PIXEL_BYTES>();
            let row = row.iter().take(self.width);
            match self.order {
                Order::Rgba => pixels
                    .extend(row.map(|&[r, g, b, a]| Color32::from_rgba_premultiplied(r, g, b, a))),
                Order::Bgra => pixels
                    .extend(row.map(|&[b, g, r, a]| Color32::from_rgba_premultiplied(r, g, b, a))),
            }
        }
        ColorImage::new([self.width, self.height], pixels)
    }
}

/// A frame on its way from the GPU.
struct Flying {
    buffer: wgpu::Buffer,
    layout: Layout,
    asked: Vec<ScreenshotCallback>,
}

enum Told {
    /// One more is on its way.
    Sent,
    Came(Flying, Result<(), wgpu::BufferAsyncError>),
}

/// The buffers of a window and the thread that reads them. Dropping the ring waits for the last frame and that thread.
pub(super) struct Ring {
    /// What the window is drawn into while a frame is taken: not every surface can be copied from.
    target: wgpu::Texture,
    blitter: wgpu::util::TextureBlitter,
    layout: Layout,
    shelves: Shelves,
    // before the thread, which ends once nobody can tell it anything any more
    tell: SyncSender<Told>,
    _reader: Joined,
}

/// A thread waited for when dropped: the one of a ring holds the GPU's device, and a driver that is let go of while the
/// process ends can crash it.
struct Joined(Option<JoinHandle<()>>);

impl Drop for Joined {
    fn drop(&mut self) {
        if self.0.take().is_some_and(|thread| thread.join().is_err()) {
            log::error!("the thread for the pictures of a window panicked");
        }
    }
}

impl Ring {
    /// For a window that is drawn on textures like `like`; each frame it read asks `ctx` for a pass.
    ///
    /// # Errors
    ///
    /// In words, when the format cannot be read or no thread starts.
    pub(super) fn new(
        device: &wgpu::Device,
        like: &wgpu::Texture,
        ctx: Context,
    ) -> Result<Self, String> {
        let format = like.format();
        let order = Order::of(format)
            .ok_or_else(|| format!("no picture is read from a window in {format:?}"))?;
        // two words for each frame: nobody ever waits for room
        let (tell, told) = sync_channel(2 * RING_FRAMES_MAX);
        let shelves = Shelves::default();
        let reader = Reader {
            device: device.clone(),
            shelves: shelves.clone(),
            ctx,
        };
        let thread = std::thread::Builder::new()
            .name("window-frames".to_owned())
            .spawn(move || reader.run(&told))
            .map_err(|error| format!("no thread for the pictures of a window: {error}"))?;
        Ok(Self {
            target: target(device, like),
            blitter: wgpu::util::TextureBlitter::new(device, format),
            layout: Layout::of(like, order),
            shelves,
            tell,
            _reader: Joined(Some(thread)),
        })
    }

    /// The window is drawn on textures like `like` from now on.
    pub(super) fn fit(&mut self, device: &wgpu::Device, like: &wgpu::Texture) {
        if self.target.size() != like.size() {
            self.target = target(device, like);
            self.layout = Layout::of(like, self.layout.order);
        }
    }

    /// A buffer for the next frame; `None` while [`RING_FRAMES_MAX`] are on their way.
    pub(super) fn buffer(&self, device: &wgpu::Device) -> Option<wgpu::Buffer> {
        let size = self.layout.bytes();
        let mut shelf = self.shelves.lock();
        if shelf.taken >= RING_FRAMES_MAX {
            return None;
        }
        shelf.taken += 1;
        // the others are of the size the window had
        shelf.free.retain(|buffer| buffer.size() == size);
        let free = shelf.free.pop();
        drop(shelf);
        Some(free.unwrap_or_else(|| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("window_frame"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        }))
    }

    /// What the frame is drawn into, before [`Self::copy`].
    pub(super) fn target(&self) -> &wgpu::Texture {
        &self.target
    }

    /// Copies the frame drawn into `buffer` and onto the window's `surface`.
    pub(super) fn copy(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        buffer: &wgpu::Buffer,
        surface: &wgpu::Texture,
    ) {
        encoder.copy_texture_to_buffer(
            self.target.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(self.layout.row_bytes),
                    rows_per_image: None,
                },
            },
            self.target.size(),
        );
        let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
        self.blitter
            .copy(device, encoder, &view(&self.target), &view(surface));
    }

    /// Has `buffer` read for those who `asked`. Call it once the copy into it is submitted.
    pub(super) fn read(&self, buffer: wgpu::Buffer, asked: Vec<ScreenshotCallback>) {
        let frame = Flying {
            buffer: buffer.clone(),
            layout: self.layout,
            asked,
        };
        let tell = self.tell.clone();
        // a thread that ended did so with the device: no frame comes any more
        self.tell.send(Told::Sent).ok();
        buffer.map_async(wgpu::MapMode::Read, .., move |mapped| {
            tell.send(Told::Came(frame, mapped)).ok();
        });
    }
}

fn target(device: &wgpu::Device, like: &wgpu::Texture) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("window_frame"),
        size: like.size(),
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: like.format(),
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT
            | wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    })
}

/// The thread of a [`Ring`].
struct Reader {
    device: wgpu::Device,
    shelves: Shelves,
    ctx: Context,
}

impl Reader {
    fn run(&self, told: &Receiver<Told>) {
        let mut flying = 0_usize;
        while let ControlFlow::Continue(told) = self.next(told, flying > 0) {
            match told {
                Some(Told::Sent) => flying += 1,
                Some(Told::Came(frame, mapped)) => {
                    flying = flying.saturating_sub(1);
                    self.give(frame, mapped);
                }
                None => {}
            }
        }
    }

    /// The next word of the window or of wgpu; `None` when there was none for [`LOOK`] and the device was asked.
    fn next(&self, told: &Receiver<Told>, is_flying: bool) -> ControlFlow<(), Option<Told>> {
        if !is_flying {
            return told.recv().map_or(ControlFlow::Break(()), |told| {
                ControlFlow::Continue(Some(told))
            });
        }
        match told.recv_timeout(LOOK) {
            Ok(told) => ControlFlow::Continue(Some(told)),
            Err(RecvTimeoutError::Disconnected) => ControlFlow::Break(()),
            Err(RecvTimeoutError::Timeout) => match self.device.poll(wgpu::PollType::Poll) {
                Ok(_) => ControlFlow::Continue(None),
                Err(error) => {
                    log::error!("the pictures of a window end: {error}");
                    ControlFlow::Break(())
                }
            },
        }
    }

    fn give(&self, frame: Flying, mapped: Result<(), wgpu::BufferAsyncError>) {
        let Flying {
            buffer,
            layout,
            asked,
        } = frame;
        let image = mapped.map_err(|error| error.to_string()).and_then(|()| {
            let bytes = buffer.get_mapped_range(..);
            let bytes = bytes.map_err(|error| error.to_string())?;
            Ok(layout.image(&bytes))
        });
        let free = image.is_ok().then_some(buffer);
        if let Some(buffer) = &free {
            buffer.unmap();
        }
        let mut shelf = self.shelves.lock();
        shelf.taken = shelf.taken.saturating_sub(1);
        shelf.free.extend(free);
        drop(shelf);
        match image {
            Ok(image) => {
                let image = Arc::new(image);
                for one in asked {
                    one.complete(Arc::clone(&image));
                }
            }
            Err(error) => log::error!("a picture of a window was not read: {error}"),
        }
        // also after a failure: those that waited for a buffer have one now
        self.ctx.request_repaint();
    }
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::mpsc::{Sender, channel};

    use super::*;

    /// Far more than a frame takes, for a thread that hangs.
    const HANGS: Duration = Duration::from_secs(60);

    /// A picture and what it was asked for as.
    type Named = (&'static str, Arc<ColorImage>);

    struct Window {
        device: wgpu::Device,
        queue: wgpu::Queue,
        surface: wgpu::Texture,
        ring: Ring,
        send: Sender<Named>,
        came: Receiver<Named>,
        ctx: Context,
    }

    fn surface(
        device: &wgpu::Device,
        [width, height]: [u32; 2],
        format: wgpu::TextureFormat,
    ) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
    }

    impl Window {
        fn new(size: [u32; 2], format: wgpu::TextureFormat) -> Self {
            let instance =
                wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
            let adapter = pollster::block_on(instance.request_adapter(&Default::default()));
            let adapter = adapter.expect("a GPU, or Mesa's software one");
            let (device, queue) =
                pollster::block_on(adapter.request_device(&Default::default())).expect("a device");
            let surface = surface(&device, size, format);
            let ctx = Context::default();
            let (send, came) = channel();
            let ring = Ring::new(&device, &surface, ctx.clone()).expect("a ring");
            Self {
                device,
                queue,
                surface,
                ring,
                send,
                came,
                ctx,
            }
        }

        /// Draws a frame: the left half of `left`, the rest blue.
        fn draw(&self, left: [u8; 3], buffer: wgpu::Buffer, name: &'static str) {
            let target = self.ring.target();
            let is_bgra = target.format() == wgpu::TextureFormat::Bgra8Unorm;
            let mut encoder = self.device.create_command_encoder(&Default::default());
            let pixel = |x: u32| {
                let [r, g, b] = if x < target.width() / 2 {
                    left
                } else {
                    [0, 0, 255]
                };
                if is_bgra {
                    [b, g, r, 255]
                } else {
                    [r, g, b, 255]
                }
            };
            let row: Vec<u8> = (0..target.width()).flat_map(pixel).collect();
            let source = self.device.create_texture(&wgpu::TextureDescriptor {
                label: None,
                size: target.size(),
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: target.format(),
                usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            self.queue.write_texture(
                source.as_image_copy(),
                &row.repeat(target.height() as usize),
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(target.width() * PIXEL_BYTES as u32),
                    rows_per_image: None,
                },
                target.size(),
            );
            let view = |texture: &wgpu::Texture| texture.create_view(&Default::default());
            let blitter = &self.ring.blitter;
            blitter.copy(&self.device, &mut encoder, &view(&source), &view(target));
            self.ring
                .copy(&self.device, &mut encoder, &buffer, &self.surface);
            self.queue.submit([encoder.finish()]);
            let send = self.send.clone();
            let asked = ScreenshotCallback::new(move |image| drop(send.send((name, image))));
            self.ring.read(buffer, vec![asked]);
        }

        fn buffer(&self) -> Option<wgpu::Buffer> {
            self.ring.buffer(&self.device)
        }

        /// The next picture, after a check that it shows `left` and blue.
        fn check(&self, left: [u8; 3], size: [usize; 2], name: &str) {
            let (asked, image) = self.came.recv_timeout(HANGS).expect("a picture");
            assert_eq!(asked, name);
            assert_eq!(image.resolution(), size);
            for (at, pixel) in image.pixels().iter().enumerate() {
                let [r, g, b] = if at % size[0] < size[0] / 2 {
                    left
                } else {
                    [0, 0, 255]
                };
                assert_eq!(*pixel, Color32::from_rgb(r, g, b), "pixel {at} of {name}");
            }
        }
    }

    #[test]
    fn a_picture_has_the_colours_of_the_window_in_both_orders() {
        for format in [
            wgpu::TextureFormat::Rgba8Unorm,
            wgpu::TextureFormat::Bgra8Unorm,
        ] {
            // rows that wgpu pads
            let window = Window::new([33, 7], format);
            let buffer = window.buffer().expect("a free one");
            window.draw([250, 100, 3], buffer, "one");
            window.check([250, 100, 3], [33, 7], "one");
        }
    }

    #[test]
    fn pictures_from_before_and_after_a_resize_are_whole() {
        let mut window = Window::new([200, 100], wgpu::TextureFormat::Bgra8Unorm);
        let buffer = window.buffer().expect("a free one");
        window.draw([255, 0, 0], buffer, "wide");
        window.surface = surface(&window.device, [90, 210], wgpu::TextureFormat::Bgra8Unorm);
        window.ring.fit(&window.device, &window.surface);
        let buffer = window.buffer().expect("a free one");
        window.draw([0, 255, 0], buffer, "tall");
        window.check([255, 0, 0], [200, 100], "wide");
        window.check([0, 255, 0], [90, 210], "tall");
    }

    /// It holds the device: let go of while the process ends, a driver can crash.
    #[test]
    fn the_thread_ends_with_the_ring_and_reads_the_last_picture() {
        let window = Window::new([64, 64], wgpu::TextureFormat::Rgba8Unorm);
        let buffer = window.buffer().expect("a free one");
        window.draw([9, 8, 7], buffer, "last");
        let Window { ring, came, .. } = window;
        let shelves = ring.shelves.clone();
        drop(ring);
        assert_eq!(Arc::strong_count(&shelves.0), 1, "the thread holds none");
        let (name, _) = came.try_recv().expect("it is there already");
        assert_eq!(name, "last");
    }

    #[test]
    fn a_full_ring_gives_no_buffer_until_a_picture_came() {
        let window = Window::new([64, 64], wgpu::TextureFormat::Rgba8Unorm);
        let passes = Arc::new(AtomicUsize::new(0));
        let (count, (tell, told)) = (Arc::clone(&passes), sync_channel(RING_FRAMES_MAX));
        window.ctx.set_request_repaint_callback(move |_| {
            count.fetch_add(1, Ordering::Relaxed);
            tell.try_send(()).ok();
        });
        let mut buffers: Vec<_> = std::iter::from_fn(|| window.buffer()).collect();
        assert_eq!(buffers.len(), RING_FRAMES_MAX);
        let first = buffers.pop().expect("one");
        window.draw([1, 2, 3], first.clone(), "one");
        window.check([1, 2, 3], [64, 64], "one");
        told.recv_timeout(HANGS).expect("a pass is asked for");
        assert!(passes.load(Ordering::Relaxed) > 0);
        assert_eq!(window.buffer(), Some(first), "the same one again");
        assert_eq!(window.buffer(), None);
    }
}
