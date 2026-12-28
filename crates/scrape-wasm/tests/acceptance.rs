//! Acceptance tests for #271 (configured parse errors) and #275 (binding parity).

#![cfg(target_arch = "wasm32")]
#![expect(clippy::unwrap_used, reason = "a failed call must fail the test")]

use scrape_wasm::{Soup, SoupConfig};
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_test::*;

wasm_bindgen_test_configure!(run_in_browser);

#[wasm_bindgen_test]
fn test_soup_new_strict_mode_malformed_is_an_error() {
    let html = "<!DOCTYPE html><html><body></span></body></html>";
    let mut config = SoupConfig::new();
    config.set_strict_mode(true.into()).unwrap();

    assert!(Soup::new(html.into(), Some(JsValue::from(config).unchecked_into())).is_err());
    assert!(Soup::new(html.into(), None).is_ok());
}

#[wasm_bindgen_test]
fn test_soup_new_max_depth_exceeded_is_an_error() {
    let mut config = SoupConfig::new();
    config.set_max_depth(2.into()).unwrap();

    assert!(
        Soup::new(
            "<div><div><div>x</div></div></div>".into(),
            Some(JsValue::from(config).unchecked_into())
        )
        .is_err()
    );
}

#[wasm_bindgen_test]
fn test_children_by_name_ignores_ascii_case() {
    let Ok(soup) = Soup::new("<section><div>a</div><p>b</p></section>".into(), None) else {
        panic!("parse failed")
    };
    let Some(section) = soup.find("section".into()).ok().flatten() else { panic!("no section") };

    assert_eq!(section.children_by_name("DIV".into()).unwrap().len(), 1);
}

#[wasm_bindgen_test]
fn test_text_nodes_returns_descendants_in_document_order() {
    let Ok(soup) = Soup::new("<div>a<b>b<i>c</i></b>d</div>".into(), None) else {
        panic!("parse failed")
    };
    let Some(div) = soup.find("div".into()).ok().flatten() else { panic!("no div") };

    assert_eq!(div.text_nodes(), ["a", "b", "c", "d"]);
}
