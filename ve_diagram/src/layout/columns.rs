//! A column for every item: one after the last of those that lead to it.

use super::level::{At, Item, Wire};
use crate::model::Column;

/// The column of each item, from 1: column 0 is the level's left border.
pub(super) fn assign(items: &[Item], wires: &[Wire]) -> Vec<usize> {
    let mut next: Vec<Vec<usize>> = vec![Vec::new(); items.len()];
    for w in wires {
        if let (At::Item(a), At::Item(b)) = (w.from.at, w.to.at)
            && a != b
            // Nothing holds back a first one, and nothing waits for a last one.
            && items[b].column != Column::First
            && items[a].column != Column::Last
        {
            next[a].push(b);
        }
    }
    for n in &mut next {
        n.sort_unstable();
        n.dedup();
    }
    let sorted = cut_loops(&mut next);
    let mut columns = vec![1; items.len()];
    for &a in &sorted {
        for &b in &next[a] {
            columns[b] = columns[b].max(columns[a] + 1);
        }
    }
    // One with more ways out than in moves up to what it leads to, so its edges are short.
    let mut into = vec![0; items.len()];
    for &b in next.iter().flatten() {
        into[b] += 1;
    }
    for &a in sorted.iter().rev() {
        if items[a].column == Column::Auto
            && next[a].len() > into[a]
            && let Some(first) = next[a].iter().map(|&b| columns[b]).min()
        {
            columns[a] = first - 1;
        }
    }
    let last = columns.iter().copied().max().unwrap_or(1);
    for (c, item) in columns.iter_mut().zip(items) {
        match item.column {
            Column::Auto => {}
            Column::First => *c = 1,
            Column::Last => *c = last,
        }
    }
    close_gaps(&mut columns);
    columns
}

/// Drops the edges that close a loop, found by walking from the items nothing leads to, and gives the items sorted
/// along the edges left.
fn cut_loops(next: &mut [Vec<usize>]) -> Vec<usize> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        New,
        Open,
        Done,
    }
    let mut led_to = vec![false; next.len()];
    for &b in next.iter().flatten() {
        led_to[b] = true;
    }
    let starts = (0..next.len()).filter(|&i| !led_to[i]);
    let mut marks = vec![Mark::New; next.len()];
    let mut done = Vec::with_capacity(next.len());
    let mut cut = Vec::new();
    for start in starts.chain(0..next.len()) {
        if marks[start] != Mark::New {
            continue;
        }
        marks[start] = Mark::Open;
        let mut path = vec![(start, 0)];
        while let Some((at, tried)) = path.last_mut() {
            let at = *at;
            let Some(&to) = next[at].get(*tried) else {
                marks[at] = Mark::Done;
                done.push(at);
                path.pop();
                continue;
            };
            *tried += 1;
            match marks[to] {
                Mark::New => {
                    marks[to] = Mark::Open;
                    path.push((to, 0));
                }
                Mark::Open => cut.push((at, to)),
                Mark::Done => {}
            }
        }
    }
    for (a, b) in cut {
        next[a].retain(|&n| n != b);
    }
    done.reverse();
    done
}

/// Leaves no column without an item.
fn close_gaps(columns: &mut [usize]) {
    let mut used: Vec<usize> = columns.to_vec();
    used.sort_unstable();
    used.dedup();
    for c in columns {
        *c = used.partition_point(|u| u < c) + 1;
    }
}
