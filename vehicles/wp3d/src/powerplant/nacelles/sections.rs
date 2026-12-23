//! Nacelle cross-sections by fuselage station, and the smooth curve through them.

#[derive(Clone, Copy)]
pub(super) struct NacelleSection {
    pub(super) fs_in: f32,
    pub(super) half_w_in: f32,
    pub(super) top_wl_in: f32,
    pub(super) bot_wl_in: f32,
    pub(super) mid_wl_in: f32,
}

// Crown and keel lines were read off two photographs (`ext_09`, `ext_14`) and the NASA Fig 2-2
// side view: the cowl peaks just behind the intake and slopes about 8 deg down to the exhaust.
pub(super) const INBOARD_SECTIONS: &[NacelleSection] = &[
    NacelleSection {
        fs_in: 449.0,
        half_w_in: 16.0,
        top_wl_in: 142.8,
        bot_wl_in: 110.8,
        mid_wl_in: 126.8,
    },
    NacelleSection {
        fs_in: 453.0,
        half_w_in: 18.6,
        top_wl_in: 150.0,
        bot_wl_in: 106.6,
        mid_wl_in: 126.8,
    },
    NacelleSection {
        fs_in: 462.0,
        half_w_in: 21.2,
        top_wl_in: 158.6,
        bot_wl_in: 103.0,
        mid_wl_in: 127.2,
    },
    NacelleSection {
        fs_in: 480.0,
        half_w_in: 22.2,
        top_wl_in: 163.0,
        bot_wl_in: 98.0,
        mid_wl_in: 128.0,
    },
    NacelleSection {
        fs_in: 500.0,
        half_w_in: 23.2,
        top_wl_in: 164.0,
        bot_wl_in: 90.5,
        mid_wl_in: 127.0,
    },
    NacelleSection {
        fs_in: 515.0,
        half_w_in: 23.5,
        top_wl_in: 163.0,
        bot_wl_in: 84.6,
        mid_wl_in: 125.0,
    },
    NacelleSection {
        fs_in: 545.0,
        half_w_in: 23.5,
        top_wl_in: 159.8,
        bot_wl_in: 82.0,
        mid_wl_in: 122.5,
    },
    NacelleSection {
        fs_in: 585.0,
        half_w_in: 23.5,
        top_wl_in: 154.8,
        bot_wl_in: 81.6,
        mid_wl_in: 120.5,
    },
    NacelleSection {
        fs_in: 635.0,
        half_w_in: 23.0,
        top_wl_in: 148.4,
        bot_wl_in: 84.6,
        mid_wl_in: 119.0,
    },
    NacelleSection {
        fs_in: 675.0,
        half_w_in: 20.5,
        top_wl_in: 143.4,
        bot_wl_in: 97.0,
        mid_wl_in: 122.0,
    },
    NacelleSection {
        fs_in: 715.0,
        half_w_in: 16.5,
        top_wl_in: 140.0,
        bot_wl_in: 107.0,
        mid_wl_in: 125.0,
    },
    NacelleSection {
        fs_in: 744.0,
        half_w_in: 12.2,
        top_wl_in: 138.6,
        bot_wl_in: 118.6,
        mid_wl_in: 128.6,
    },
];

pub(super) const OUTBOARD_SECTIONS: &[NacelleSection] = &[
    NacelleSection {
        fs_in: 455.0,
        half_w_in: 16.0,
        top_wl_in: 157.4,
        bot_wl_in: 125.4,
        mid_wl_in: 141.4,
    },
    NacelleSection {
        fs_in: 459.0,
        half_w_in: 18.4,
        top_wl_in: 164.6,
        bot_wl_in: 121.4,
        mid_wl_in: 141.4,
    },
    NacelleSection {
        fs_in: 468.0,
        half_w_in: 20.6,
        top_wl_in: 173.0,
        bot_wl_in: 119.4,
        mid_wl_in: 142.0,
    },
    NacelleSection {
        fs_in: 486.0,
        half_w_in: 21.4,
        top_wl_in: 177.6,
        bot_wl_in: 119.2,
        mid_wl_in: 143.5,
    },
    NacelleSection {
        fs_in: 506.0,
        half_w_in: 22.0,
        top_wl_in: 178.8,
        bot_wl_in: 117.4,
        mid_wl_in: 144.5,
    },
    NacelleSection {
        fs_in: 550.0,
        half_w_in: 22.0,
        top_wl_in: 172.6,
        bot_wl_in: 115.6,
        mid_wl_in: 143.5,
    },
    NacelleSection {
        fs_in: 600.0,
        half_w_in: 21.0,
        top_wl_in: 165.2,
        bot_wl_in: 116.4,
        mid_wl_in: 142.0,
    },
    NacelleSection {
        fs_in: 640.0,
        half_w_in: 18.6,
        top_wl_in: 159.2,
        bot_wl_in: 119.8,
        mid_wl_in: 141.0,
    },
    NacelleSection {
        fs_in: 675.0,
        half_w_in: 15.0,
        top_wl_in: 154.6,
        bot_wl_in: 128.0,
        mid_wl_in: 141.5,
    },
    NacelleSection {
        fs_in: 696.0,
        half_w_in: 11.4,
        top_wl_in: 152.2,
        bot_wl_in: 133.4,
        mid_wl_in: 142.8,
    },
];

pub(super) fn interpolate_section(inboard: bool, fs_in: f32) -> NacelleSection {
    let table = if inboard {
        INBOARD_SECTIONS
    } else {
        OUTBOARD_SECTIONS
    };
    let first = table.first().copied().unwrap_or(NacelleSection {
        fs_in: 449.0,
        half_w_in: 16.0,
        top_wl_in: 142.8,
        bot_wl_in: 110.8,
        mid_wl_in: 126.8,
    });
    let last = table.last().copied().unwrap_or(first);
    if fs_in <= first.fs_in {
        return first;
    }
    let Some(k) = table
        .windows(2)
        .position(|pair| pair.last().is_some_and(|b| fs_in <= b.fs_in))
    else {
        return last;
    };
    let at = |i: usize| table.get(i).copied().unwrap_or(last);
    let (a, b) = (at(k), at(k.wrapping_add(1)));
    let (before, after) = (at(k.saturating_sub(1)), at(k.wrapping_add(2)));
    let span = (b.fs_in - a.fs_in).max(1e-4);
    let t = ((fs_in - a.fs_in) / span).clamp(0.0, 1.0);
    // Cubic Hermite through the table so the cowl has no crease at the tabulated stations.
    let curve = |pick: fn(&NacelleSection) -> f32| -> f32 {
        let slope = |p: &NacelleSection, q: &NacelleSection| {
            (pick(q) - pick(p)) / (q.fs_in - p.fs_in).max(1e-4)
        };
        let (m0, m1) = (slope(&before, &b) * span, slope(&a, &after) * span);
        let (t2, t3) = (t * t, t * t * t);
        pick(&a) * (2.0 * t3 - 3.0 * t2 + 1.0)
            + m0 * (t3 - 2.0 * t2 + t)
            + pick(&b) * (3.0 * t2 - 2.0 * t3)
            + m1 * (t3 - t2)
    };
    NacelleSection {
        fs_in,
        half_w_in: curve(|s| s.half_w_in),
        top_wl_in: curve(|s| s.top_wl_in),
        bot_wl_in: curve(|s| s.bot_wl_in),
        mid_wl_in: curve(|s| s.mid_wl_in),
    }
}

pub(super) fn table_front_fs(inboard: bool) -> f32 {
    let table = if inboard {
        INBOARD_SECTIONS
    } else {
        OUTBOARD_SECTIONS
    };
    table.first().map_or(449.0, |s| s.fs_in)
}
