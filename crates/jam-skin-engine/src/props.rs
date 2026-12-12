//! Eigenschaften lesen (`skin-object-model.md` §4, `skin-layout.md` §2.1/§3).

use jam_skin_format::xml::Element;

/// `property`-Elemente unter `properties` eines Objekts.
pub(crate) fn properties(obj: &Element) -> Vec<Element> {
    obj.children_named("properties")
        .flat_map(|p| p.children_named("property"))
        .cloned()
        .collect()
}

/// Eigenschaft nach Namen (ohne Groß-/Kleinschreibung).
pub(crate) fn find<'a>(props: &'a [Element], name: &str) -> Option<&'a Element> {
    props.iter().find(|p| {
        p.get_attr("name")
            .is_some_and(|n| n.eq_ignore_ascii_case(name))
    })
}

/// Wert (`value`) einer Eigenschaft.
pub(crate) fn value<'a>(props: &'a [Element], name: &str) -> Option<&'a str> {
    find(props, name)?.get_attr("value")
}

/// Bool `True`/`False` (ohne Groß-/Kleinschreibung), auch `1`/`0`.
pub(crate) fn parse_bool(s: &str) -> Option<bool> {
    let s = s.trim();
    if s.eq_ignore_ascii_case("true") || s == "1" {
        Some(true)
    } else if s.eq_ignore_ascii_case("false") || s == "0" {
        Some(false)
    } else {
        None
    }
}

/// Ganzzahl; Kommazahlen werden abgeschnitten.
pub(crate) fn parse_int(s: &str) -> Option<i32> {
    let s = s.trim();
    s.parse::<i32>().ok().or_else(|| {
        let f: f64 = s.parse().ok()?;
        f.is_finite().then(|| f.clamp(-1e9, 1e9) as i32)
    })
}

/// Komma-Liste von genau `N` Ganzzahlen.
pub(crate) fn parse_list<const N: usize>(s: &str) -> Option<[i32; N]> {
    let v: Vec<i32> = s.split(',').map(parse_int).collect::<Option<_>>()?;
    v.try_into().ok()
}

/// Farbe als ARGB (Wert modulo 2³², vorzeichenbehaftet oder vorzeichenlos).
pub(crate) fn parse_color(s: &str) -> Option<u32> {
    let v: i64 = s.trim().parse().ok()?;
    (-(1i64 << 31)..(1i64 << 32))
        .contains(&v)
        .then_some(v as u32)
}

/// `Color` als einfache Eigenschaft (`value`) oder zusammengesetzt (`Color.Value`).
pub(crate) fn color(props: &[Element], name: &str) -> Option<u32> {
    let p = find(props, name)?;
    if let Some(v) = p.get_attr("value") {
        return parse_color(v);
    }
    p.children_named("property")
        .find(|c| {
            c.get_attr("name")
                .is_some_and(|n| n.eq_ignore_ascii_case("Value"))
        })
        .and_then(|c| c.get_attr("value"))
        .and_then(parse_color)
}
