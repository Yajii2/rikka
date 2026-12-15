pub(crate) fn distribute(total: i32, shares: &[f64], minima: &[i32]) -> Vec<i32> {
    let count = shares.len();
    if count == 0 {
        return Vec::new();
    }
    let least: i32 = minima.iter().sum();
    if least >= total {
        return rounded(
            total,
            &minima
                .iter()
                .map(|&min| f64::from(min.max(1)))
                .collect::<Vec<_>>(),
        );
    }
    let mut fixed: Vec<Option<i32>> = vec![None; count];
    loop {
        let free_total = total - fixed.iter().flatten().sum::<i32>();
        let free_share: f64 = shares
            .iter()
            .zip(&fixed)
            .filter(|(_, fixed)| fixed.is_none())
            .map(|(share, _)| share.max(0.0))
            .sum();
        let mut pinned = false;
        for index in 0..count {
            if fixed[index].is_some() {
                continue;
            }
            let wanted = match free_share > 0.0 {
                true => f64::from(free_total) * shares[index].max(0.0) / free_share,
                false => 0.0,
            };
            if wanted < f64::from(minima[index]) {
                fixed[index] = Some(minima[index]);
                pinned = true;
            }
        }
        if !pinned || fixed.iter().all(Option::is_some) {
            break;
        }
    }
    let free_total = total - fixed.iter().flatten().sum::<i32>();
    let free: Vec<f64> = shares
        .iter()
        .zip(&fixed)
        .filter(|(_, fixed)| fixed.is_none())
        .map(|(share, _)| share.max(0.0))
        .collect();
    let mut free = rounded(free_total, &free).into_iter();
    fixed
        .into_iter()
        .map(|fixed| fixed.unwrap_or_else(|| free.next().unwrap_or(0)))
        .collect()
}

fn rounded(total: i32, weights: &[f64]) -> Vec<i32> {
    let sum: f64 = weights.iter().sum();
    if weights.is_empty() {
        return Vec::new();
    }
    let mut lengths = Vec::with_capacity(weights.len());
    let mut reached = 0.0;
    let mut placed = 0;
    for weight in weights {
        reached += match sum > 0.0 {
            true => weight / sum,
            false => 1.0 / weights.len() as f64,
        };
        let edge = (reached * f64::from(total)).round() as i32;
        lengths.push(edge - placed);
        placed = edge;
    }
    if let Some(last) = lengths.last_mut() {
        *last += total - placed;
    }
    lengths
}

pub(crate) fn normalized(shares: &mut [f64]) {
    let sum: f64 = shares.iter().map(|share| share.max(0.0)).sum();
    let count = shares.len() as f64;
    for share in shares.iter_mut() {
        *share = match sum > 0.0 {
            true => share.max(0.0) / sum,
            false => 1.0 / count,
        };
    }
}
