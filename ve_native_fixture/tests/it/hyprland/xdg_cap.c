/* Preloaded into a Hyprland that runs inside sway: sway offers xdg_wm_base 5, Hyprland's backend binds version 6
 * without asking and would be thrown out. This caps the bind at 5 and passes every other request on as it is. */
#include <stdarg.h>
#include <string.h>
#include <wayland-client-core.h>
#include <wayland-util.h>

struct wl_proxy *wl_proxy_marshal_flags(struct wl_proxy *proxy, uint32_t opcode,
                                        const struct wl_interface *interface, uint32_t version,
                                        uint32_t flags, ...) {
  union wl_argument args[20];
  int n = 0;
  /* a proxy starts with its interface, which holds the signature of each request */
  const struct wl_interface *own = *(const struct wl_interface **)proxy;
  va_list ap;
  va_start(ap, flags);
  for (const char *s = own->methods[opcode].signature; *s; s++) {
    switch (*s) {
      case 'i': args[n++].i = va_arg(ap, int32_t); break;
      case 'u': args[n++].u = va_arg(ap, uint32_t); break;
      case 'f': args[n++].f = va_arg(ap, wl_fixed_t); break;
      case 's': args[n++].s = va_arg(ap, const char *); break;
      case 'o': args[n++].o = va_arg(ap, struct wl_object *); break;
      case 'n': (void)va_arg(ap, void *); args[n++].o = NULL; break;
      case 'a': args[n++].a = va_arg(ap, struct wl_array *); break;
      case 'h': args[n++].h = va_arg(ap, int32_t); break;
      default: break; /* a version digit or '?' */
    }
  }
  va_end(ap);
  int is_bind = strcmp(wl_proxy_get_class(proxy), "wl_registry") == 0 && interface != NULL;
  if (is_bind && strcmp(interface->name, "xdg_wm_base") == 0 && version > 5) {
    version = 5;
    args[2].u = 5;
  }
  return wl_proxy_marshal_array_flags(proxy, opcode, interface, version, flags, args);
}
