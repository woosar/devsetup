use anyhow::{Context as _, Result, bail};
use serde_json::{Map, Value, json};

use crate::options::palette::Palette;

/// Windows Terminal's scheme keys for ANSI 0..7; it says purple where others say magenta.
const WT_NAMES: [&str; 8] = [
    "black", "red", "green", "yellow", "blue", "purple", "cyan", "white",
];

pub fn themed_settings(mut settings: Value, palette: &Palette) -> Result<Value> {
    let root = settings
        .as_object_mut()
        .context("settings.json is not a JSON object")?;
    upsert_scheme(root, palette);
    set_profile_schemes(root, palette.name())?;
    Ok(settings)
}

fn upsert_scheme(root: &mut Map<String, Value>, palette: &Palette) {
    let schemes = root.entry("schemes").or_insert_with(|| json!([]));
    let Some(list) = schemes.as_array_mut() else {
        *schemes = json!([wt_scheme(palette)]);
        return;
    };
    let scheme = wt_scheme(palette);
    match list
        .iter_mut()
        .find(|existing| existing["name"] == palette.name())
    {
        Some(existing) => *existing = scheme,
        None => list.push(scheme),
    }
}

#[must_use]
fn wt_scheme(palette: &Palette) -> Value {
    let mut scheme = Map::new();
    scheme.insert("name".into(), palette.name().into());
    scheme.insert("background".into(), palette.background().into());
    scheme.insert("foreground".into(), palette.foreground().into());
    scheme.insert("cursorColor".into(), palette.cursor().into());
    scheme.insert(
        "selectionBackground".into(),
        palette.selection_background().into(),
    );
    for (index, name) in WT_NAMES.iter().enumerate() {
        scheme.insert((*name).into(), palette.normal(index).into());
        scheme.insert(
            format!("bright{}{}", name[..1].to_uppercase(), &name[1..]),
            palette.bright(index).into(),
        );
    }
    Value::Object(scheme)
}

fn set_profile_schemes(root: &mut Map<String, Value>, name: &str) -> Result<()> {
    let profiles = root.entry("profiles").or_insert_with(|| json!({}));
    let Some(profiles) = profiles.as_object_mut() else {
        bail!(
            "settings.json uses the old list-only \"profiles\" format; open Windows Terminal once to migrate it"
        );
    };
    let defaults = profiles.entry("defaults").or_insert_with(|| json!({}));
    if let Some(defaults) = defaults.as_object_mut() {
        defaults.insert("colorScheme".into(), name.into());
    }
    // Generated profiles (WSL distros, and the Ubuntu fragment with its own Ubuntu-ColorScheme)
    // carry a `source` and may get a scheme from outside settings.json that beats the defaults,
    // so they are pinned explicitly.
    let pinned = profiles
        .get_mut("list")
        .and_then(Value::as_array_mut)
        .into_iter()
        .flatten()
        .filter_map(Value::as_object_mut);
    pinned
        .filter(|profile| profile.contains_key("colorScheme") || profile.contains_key("source"))
        .for_each(|profile| {
            profile.insert("colorScheme".into(), name.into());
        });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::options::palette::OSAKA_JADE;
    use crate::steps::shell::theme::windows::jsonc::parse_jsonc;

    #[test]
    fn adds_scheme_and_default_and_switches_pinned_profiles() {
        let settings = json!({
            "profiles": {"defaults": {"font": {"face": "Meslo"}}, "list": [{"name": "cmd", "colorScheme": "Campbell"}, {"name": "pwsh"}, {"name": "Ubuntu", "source": "CanonicalGroupLimited.Ubuntu_79rhkp1fndgsc"}]},
            "schemes": [{"name": "Osaka Jade", "background": "#000000"}]
        });
        let themed = themed_settings(settings, &OSAKA_JADE).unwrap();
        assert_eq!(themed["profiles"]["defaults"]["colorScheme"], "Osaka Jade");
        assert_eq!(themed["profiles"]["defaults"]["font"]["face"], "Meslo");
        assert_eq!(themed["profiles"]["list"][0]["colorScheme"], "Osaka Jade");
        assert!(themed["profiles"]["list"][1].get("colorScheme").is_none());
        assert_eq!(themed["profiles"]["list"][2]["colorScheme"], "Osaka Jade");
        assert_eq!(themed["schemes"].as_array().unwrap().len(), 1);
        assert_eq!(themed["schemes"][0]["brightPurple"], OSAKA_JADE.bright(5));
        assert_eq!(
            themed_settings(themed.clone(), &OSAKA_JADE).unwrap(),
            themed
        );
    }

    #[test]
    fn empty_settings_get_a_minimal_file() {
        let themed = themed_settings(parse_jsonc("").unwrap(), &OSAKA_JADE).unwrap();
        assert_eq!(themed["profiles"]["defaults"]["colorScheme"], "Osaka Jade");
    }
}
