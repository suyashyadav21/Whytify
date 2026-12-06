//! Equalizer part of the sound effects popover: built-in and saved curves, then one line per band.

use dioxus::prelude::*;

use super::effects_parts::FxRow;
use crate::features::settings::boot;
use crate::i18n::t;
use crate::player::effects::{self, Fx, EQ_FREQS};
use crate::store::settings::{
    EqMode, EqPreset, PeqBand, PeqPreset, PeqType, EQ_BANDS, EQ_MAX_DB, EQ_NAME_MAX,
    EQ_PRESETS_MAX, PEQ_BANDS_MAX, PEQ_FREQ_MAX, PEQ_FREQ_MIN, PEQ_Q_X10_MAX, PEQ_Q_X10_MIN,
};
use crate::store::{self, SettingsChange};
use crate::ui::{
    Button, ButtonSize, ButtonVariant, IconButton, IconButtonSize, SegmentedControl, TabItem,
    TextInput,
};

/// Built-in curves: (id, i18n key, gains).
pub const EQ_BUILTIN: [(&str, &str, [i8; EQ_BANDS]); 5] = [
    ("flat", "fx.eq.flat", [0; EQ_BANDS]),
    ("bass", "fx.eq.bass", [6, 5, 4, 2, 0, 0, 0, 0, 0, 0]),
    ("vocal", "fx.eq.vocal", [-2, -2, -1, 1, 3, 4, 3, 1, 0, -1]),
    (
        "electronic",
        "fx.eq.electronic",
        [5, 4, 1, 0, -2, 1, 0, 2, 4, 5],
    ),
    ("rock", "fx.eq.rock", [4, 3, 2, 0, -1, -1, 1, 2, 3, 4]),
];

/// "32", "1k", "16k".
pub fn band_label(hz: u32) -> String {
    if hz >= 1000 {
        format!("{}k", hz / 1000)
    } else {
        hz.to_string()
    }
}

/// "+3 dB", "-2 dB", "0 dB".
pub fn db_text(db: i8) -> String {
    if db > 0 {
        format!("+{db} dB")
    } else {
        format!("{db} dB")
    }
}

/// The saved list with `bands` stored under `name` (replacing a preset of the same name).
pub fn with_preset(list: &[EqPreset], name: &str, bands: [i8; EQ_BANDS]) -> Vec<EqPreset> {
    let name: String = name.trim().chars().take(EQ_NAME_MAX).collect();
    let mut out: Vec<EqPreset> = list.iter().filter(|p| p.name != name).cloned().collect();
    out.push(EqPreset { name, bands });
    out
}

fn save_presets(list: Vec<EqPreset>) {
    boot::commit(SettingsChange::EqPresets(list));
}

pub fn with_peq_preset(
    list: &[PeqPreset],
    name: &str,
    preamp_db: i8,
    bands: &[PeqBand],
) -> Vec<PeqPreset> {
    let name: String = name.trim().chars().take(EQ_NAME_MAX).collect();
    let mut out: Vec<PeqPreset> = list.iter().filter(|p| p.name != name).cloned().collect();
    out.push(PeqPreset {
        name,
        preamp_db,
        bands: bands.to_vec(),
    });
    out
}

fn peq_type_label(ty: PeqType) -> String {
    match ty {
        PeqType::LowShelf => t("fx.peq.low_shelf"),
        PeqType::Peaking => t("fx.peq.peaking"),
        PeqType::HighShelf => t("fx.peq.high_shelf"),
    }
}

#[component]
fn ParametricEqBody(fx: Fx) -> Element {
    let mut naming = use_signal(|| None::<String>);
    let saved = store::settings().get().peq_presets.clone();
    let full = saved.len() >= EQ_PRESETS_MAX;
    let bands = fx.peq_slice().to_vec();
    let peq_neutral = fx.peq_preamp == 0 && bands.iter().all(|b| b.gain_db == 0);
    rsx! {
        div { class: "flex flex-col gap-2",
            if !saved.is_empty() {
                div { class: "flex flex-wrap gap-1.5",
                    for p in saved.iter().cloned() {
                        div { key: "peq-{p.name}", class: "flex items-center",
                            Button {
                                variant: if fx.peq_preamp == p.preamp_db && bands == p.bands { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                size: ButtonSize::Sm,
                                onclick: move |_| {
                                    let pre = f64::from(p.preamp_db);
                                    let b = p.bands.clone();
                                    effects::update(move |f| f.with_peq_preamp(pre).with_peq_bands(&b));
                                },
                                "{p.name}"
                            }
                            IconButton {
                                icon: "x",
                                label: format!("{} {}", t("common.delete"), p.name),
                                size: IconButtonSize::Sm,
                                onclick: {
                                    let name = p.name.clone();
                                    move |_| {
                                        let list = store::settings().get().peq_presets.clone();
                                        boot::commit(SettingsChange::PeqPresets(
                                            list.into_iter().filter(|q| q.name != name).collect(),
                                        ));
                                    }
                                },
                            }
                        }
                    }
                }
            }
            if let Some(name) = naming() {
                div { class: "flex items-center gap-1.5",
                    TextInput {
                        id: "ow-peq-name",
                        aria_label: t("fx.eq.name"),
                        placeholder: t("fx.eq.name"),
                        value: name.clone(),
                        class: "min-w-0 flex-1",
                        oninput: move |v: String| naming.set(Some(v)),
                        onsubmit: move |_| {
                            let name = naming().unwrap_or_default();
                            if !name.trim().is_empty() {
                                let list = store::settings().get().peq_presets.clone();
                                let cur = *effects::FX.peek();
                                boot::commit(SettingsChange::PeqPresets(with_peq_preset(
                                    &list,
                                    &name,
                                    cur.peq_preamp,
                                    cur.peq_slice(),
                                )));
                            }
                            naming.set(None);
                        },
                    }
                    IconButton {
                        icon: "x",
                        label: t("common.cancel"),
                        size: IconButtonSize::Sm,
                        onclick: move |_| naming.set(None),
                    }
                }
            } else if !full {
                div { class: "flex items-center gap-2",
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        disabled: peq_neutral,
                        onclick: move |_| {
                            naming.set(Some(String::new()));
                            document::eval("setTimeout(function(){var e=document.getElementById('ow-peq-name');if(e)e.focus();},30)");
                        },
                        {t("fx.eq.save")}
                    }
                    if bands.len() < PEQ_BANDS_MAX {
                        Button {
                            variant: ButtonVariant::Secondary,
                            size: ButtonSize::Sm,
                            icon: "plus",
                            onclick: move |_| {
                                let mut next = effects::FX.peek().peq_slice().to_vec();
                                if next.len() < PEQ_BANDS_MAX {
                                    next.push(PeqBand::default());
                                    effects::update(move |f| f.with_peq_bands(&next));
                                }
                            },
                            {t("fx.peq.add_band")}
                        }
                    }
                }
            }
            FxRow {
                label: t("fx.peq.preamp"),
                readout: db_text(fx.peq_preamp),
                value: f64::from(fx.peq_preamp),
                min: -f64::from(EQ_MAX_DB),
                max: f64::from(EQ_MAX_DB),
                step: 1.0,
                big_step: 3.0,
                on_input: move |v| effects::update(|f| f.with_peq_preamp(v)),
            }
            for (i, band) in bands.iter().copied().enumerate() {
                div { key: "pb-{i}", class: "flex flex-col gap-1 rounded-md border border-line bg-surface-2/50 p-2",
                    div { class: "flex items-center justify-between gap-1.5",
                        SegmentedControl {
                            items: PeqType::ALL.into_iter().map(|ty| TabItem::new(ty.id(), peq_type_label(ty))).collect(),
                            value: band.filter_type.id().to_owned(),
                            group: format!("peq-type-{i}"),
                            class: "ow-seg",
                            aria_label: t("fx.peq.type"),
                            on_change: move |v: String| {
                                let ty = match v.as_str() {
                                    "lowshelf" => PeqType::LowShelf,
                                    "highshelf" => PeqType::HighShelf,
                                    _ => PeqType::Peaking,
                                };
                                let mut next = effects::FX.peek().peq_slice().to_vec();
                                if let Some(b) = next.get_mut(i) {
                                    b.filter_type = ty;
                                    effects::update(move |f| f.with_peq_bands(&next));
                                }
                            },
                        }
                        IconButton {
                            icon: "x",
                            label: t("common.delete"),
                            size: IconButtonSize::Sm,
                            onclick: move |_| {
                                let mut next = effects::FX.peek().peq_slice().to_vec();
                                if i < next.len() {
                                    next.remove(i);
                                    effects::update(move |f| f.with_peq_bands(&next));
                                }
                            },
                        }
                    }
                    FxRow {
                        label: t("fx.peq.freq"),
                        readout: format!("{} Hz", band.freq_hz),
                        value: f64::from(band.freq_hz),
                        min: f64::from(PEQ_FREQ_MIN),
                        max: f64::from(PEQ_FREQ_MAX),
                        step: 10.0,
                        big_step: 100.0,
                        on_input: move |v: f64| {
                            let mut next = effects::FX.peek().peq_slice().to_vec();
                            if let Some(b) = next.get_mut(i) {
                                b.freq_hz = v.round().clamp(f64::from(PEQ_FREQ_MIN), f64::from(PEQ_FREQ_MAX)) as u16;
                                effects::update(move |f| f.with_peq_bands(&next));
                            }
                        },
                    }
                    FxRow {
                        label: t("fx.peq.gain"),
                        readout: db_text(band.gain_db),
                        value: f64::from(band.gain_db),
                        min: -f64::from(EQ_MAX_DB),
                        max: f64::from(EQ_MAX_DB),
                        step: 1.0,
                        big_step: 3.0,
                        on_input: move |v: f64| {
                            let mut next = effects::FX.peek().peq_slice().to_vec();
                            if let Some(b) = next.get_mut(i) {
                                b.gain_db = v.round().clamp(-f64::from(EQ_MAX_DB), f64::from(EQ_MAX_DB)) as i8;
                                effects::update(move |f| f.with_peq_bands(&next));
                            }
                        },
                    }
                    FxRow {
                        label: "Q".to_owned(),
                        readout: format!("{:.1}", f64::from(band.q_x10) / 10.0),
                        value: f64::from(band.q_x10),
                        min: f64::from(PEQ_Q_X10_MIN),
                        max: f64::from(PEQ_Q_X10_MAX),
                        step: 1.0,
                        big_step: 5.0,
                        on_input: move |v: f64| {
                            let mut next = effects::FX.peek().peq_slice().to_vec();
                            if let Some(b) = next.get_mut(i) {
                                b.q_x10 = v.round().clamp(f64::from(PEQ_Q_X10_MIN), f64::from(PEQ_Q_X10_MAX)) as u8;
                                effects::update(move |f| f.with_peq_bands(&next));
                            }
                        },
                    }
                }
            }
        }
    }
}

#[component]
pub fn EqSection(fx: Fx) -> Element {
    let peq_active = fx.eq_mode == EqMode::Parametric;
    let mut open = use_signal(|| fx.eq != [0; EQ_BANDS] || peq_active);
    let mut naming = use_signal(|| None::<String>);
    let saved = store::settings().get().eq_presets.clone();
    let full = saved.len() >= EQ_PRESETS_MAX;
    let modes = vec![
        TabItem::new("graphic", t("fx.eq.mode.graphic")),
        TabItem::new("parametric", t("fx.eq.mode.parametric")),
    ];
    let mode_val = if peq_active { "parametric" } else { "graphic" };
    rsx! {
        div { class: "flex flex-col gap-2",
            button {
                r#type: "button",
                class: "flex items-center justify-between text-sm font-semibold text-fg",
                "aria-expanded": "{open()}",
                onclick: move |_| open.toggle(),
                {t("fx.eq")}
                span { class: "text-xs text-muted", if open() { "−" } else { "+" } }
            }
            if open() {
                SegmentedControl {
                    items: modes,
                    value: mode_val.to_owned(),
                    group: "eq-mode",
                    class: "ow-seg self-start",
                    aria_label: t("fx.eq"),
                    on_change: move |v: String| {
                        let m = if v == "parametric" { EqMode::Parametric } else { EqMode::Graphic };
                        effects::update(|f| f.with_eq_mode(m));
                    },
                }
                if peq_active {
                    ParametricEqBody { fx }
                } else {
                div { class: "flex flex-wrap gap-1.5", role: "group", "aria-label": t("fx.eq"),
                    for (id, key, bands) in EQ_BUILTIN {
                        Button {
                            key: "{id}",
                            variant: if fx.eq == bands { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                            size: ButtonSize::Sm,
                            pressed: Some(fx.eq == bands),
                            onclick: move |_| effects::update(|f| f.with_eq(bands)),
                            {t(key)}
                        }
                    }
                    for p in saved.iter().cloned() {
                        div { key: "u-{p.name}", class: "flex items-center",
                            Button {
                                variant: if fx.eq == p.bands { ButtonVariant::Primary } else { ButtonVariant::Secondary },
                                size: ButtonSize::Sm,
                                pressed: Some(fx.eq == p.bands),
                                onclick: move |_| effects::update(|f| f.with_eq(p.bands)),
                                "{p.name}"
                            }
                            IconButton {
                                icon: "x",
                                label: format!("{} {}", t("common.delete"), p.name),
                                size: IconButtonSize::Sm,
                                onclick: {
                                    let name = p.name.clone();
                                    move |_| {
                                        let list = store::settings().get().eq_presets.clone();
                                        save_presets(list.into_iter().filter(|q| q.name != name).collect());
                                    }
                                },
                            }
                        }
                    }
                }
                if let Some(name) = naming() {
                    div { class: "flex items-center gap-1.5",
                        TextInput {
                            id: "ow-eq-name",
                            aria_label: t("fx.eq.name"),
                            placeholder: t("fx.eq.name"),
                            value: name.clone(),
                            class: "min-w-0 flex-1",
                            oninput: move |v: String| naming.set(Some(v)),
                            onsubmit: move |_| {
                                let name = naming().unwrap_or_default();
                                if !name.trim().is_empty() {
                                    let list = store::settings().get().eq_presets.clone();
                                    save_presets(with_preset(&list, &name, effects::FX.peek().eq));
                                }
                                naming.set(None);
                            },
                        }
                        IconButton {
                            icon: "x",
                            label: t("common.cancel"),
                            size: IconButtonSize::Sm,
                            onclick: move |_| naming.set(None),
                        }
                    }
                } else if !full {
                    Button {
                        variant: ButtonVariant::Ghost,
                        size: ButtonSize::Sm,
                        class: "self-start",
                        disabled: fx.eq == [0; EQ_BANDS],
                        onclick: move |_| {
                            naming.set(Some(String::new()));
                            document::eval("setTimeout(function(){var e=document.getElementById('ow-eq-name');if(e)e.focus();},30)");
                        },
                        {t("fx.eq.save")}
                    }
                }
                div { class: "flex flex-col",
                    for (i, hz) in EQ_FREQS.into_iter().enumerate() {
                        FxRow {
                            key: "{hz}",
                            label: band_label(hz),
                            readout: db_text(fx.eq[i]),
                            value: f64::from(fx.eq[i]),
                            min: -f64::from(EQ_MAX_DB),
                            max: f64::from(EQ_MAX_DB),
                            step: 1.0,
                            big_step: 3.0,
                            on_input: move |v| effects::update(|f| f.with_band(i, v)),
                        }
                    }
                }
                }
            }
        }
    }
}

// Local-only tests (see build.rs); `include!` keeps rustfmt from looking for the file.
#[cfg(all(test, private_tests))]
mod tests {
    include!("effects_eq_tests.rs");
}
