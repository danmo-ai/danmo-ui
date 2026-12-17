//! Reading-order helpers for the PDF text layer.

/// Order line boxes into reading order with a conservative XY-cut.
///
/// Side-by-side columns split first when a clear vertical gutter exists;
/// full-width header / footer / paragraph bands split horizontally otherwise.
pub(crate) fn order_lines(boxes: &[(f32, f32, f32, f32)]) -> Vec<usize> {
    let indices: Vec<usize> = (0..boxes.len()).collect();
    xy_order(indices, boxes)
}

fn xy_order(mut indices: Vec<usize>, boxes: &[(f32, f32, f32, f32)]) -> Vec<usize> {
    if indices.len() <= 1 {
        return indices;
    }
    let heights: Vec<f32> = indices
        .iter()
        .map(|index| (boxes[*index].3 - boxes[*index].1).abs().max(1.0))
        .collect();
    let median = median(&heights);
    if let Some((left, right)) = column_split(&indices, boxes, 18.0_f32.max(median * 1.6)) {
        let mut ordered = xy_order(left, boxes);
        ordered.extend(xy_order(right, boxes));
        return ordered;
    }
    if let Some((top, bottom)) = row_split(&indices, boxes, 6.0_f32.max(median * 0.8)) {
        let mut ordered = xy_order(top, boxes);
        ordered.extend(xy_order(bottom, boxes));
        return ordered;
    }
    indices.sort_by(|a, b| {
        boxes[*a]
            .1
            .total_cmp(&boxes[*b].1)
            .then(boxes[*a].0.total_cmp(&boxes[*b].0))
    });
    indices
}

fn median(values: &[f32]) -> f32 {
    let mut sorted = values.to_vec();
    sorted.sort_by(f32::total_cmp);
    sorted.get(sorted.len() / 2).copied().unwrap_or(10.0)
}

fn column_split(
    indices: &[usize],
    boxes: &[(f32, f32, f32, f32)],
    min_gutter: f32,
) -> Option<(Vec<usize>, Vec<usize>)> {
    let mut ordered: Vec<(f32, f32, usize)> = indices
        .iter()
        .map(|index| {
            let b = boxes[*index];
            (b.0, b.2, *index)
        })
        .collect();
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut max_right = ordered.first()?.1;
    let mut best: Option<(f32, usize)> = None;
    for (position, (left, _, _)) in ordered.iter().enumerate().skip(1) {
        let gap = left - max_right;
        if gap >= min_gutter
            && position >= 2
            && ordered.len() - position >= 2
            && best.is_none_or(|(best_gap, _)| gap > best_gap)
        {
            best = Some((gap, position));
        }
        max_right = max_right.max(ordered[position].1);
    }
    let (_, split) = best?;
    let left: Vec<usize> = ordered[..split]
        .iter()
        .map(|(_, _, index)| *index)
        .collect();
    let right: Vec<usize> = ordered[split..]
        .iter()
        .map(|(_, _, index)| *index)
        .collect();
    Some((left, right))
}

fn row_split(
    indices: &[usize],
    boxes: &[(f32, f32, f32, f32)],
    min_gap: f32,
) -> Option<(Vec<usize>, Vec<usize>)> {
    let mut ordered: Vec<(f32, f32, usize)> = indices
        .iter()
        .map(|index| {
            let b = boxes[*index];
            (b.1, b.3, *index)
        })
        .collect();
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1)));
    let mut max_bottom = ordered.first()?.1;
    let mut best: Option<(f32, usize)> = None;
    for (position, (top, _, _)) in ordered.iter().enumerate().skip(1) {
        let gap = top - max_bottom;
        if gap >= min_gap && best.is_none_or(|(best_gap, _)| gap > best_gap) {
            best = Some((gap, position));
        }
        max_bottom = max_bottom.max(ordered[position].1);
    }
    let (_, split) = best?;
    let top: Vec<usize> = ordered[..split]
        .iter()
        .map(|(_, _, index)| *index)
        .collect();
    let bottom: Vec<usize> = ordered[split..]
        .iter()
        .map(|(_, _, index)| *index)
        .collect();
    Some((top, bottom))
}
