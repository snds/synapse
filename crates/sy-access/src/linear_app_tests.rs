//! L8.11: the Linear app token's sign-in, with Linear answered by hand. LS29's test.

use crate::linear_app::{MIRROR_SCOPES, check_granted, mint};
use crate::signin::{Answer, Http, Secret};
use std::cell::RefCell;

type Sent = Vec<(String, Vec<(String, String)>)>;

struct Fake {
    status: u16,
    body: String,
    seen: RefCell<Sent>,
}

impl Fake {
    fn new(status: u16, body: &str) -> Self {
        Self {
            status,
            body: body.into(),
            seen: RefCell::default(),
        }
    }
}

impl Http for Fake {
    fn post_form(&self, url: &str, form: &[(&str, &str)]) -> Result<Answer, String> {
        self.seen.borrow_mut().push((
            url.into(),
            form.iter()
                .map(|(k, v)| ((*k).into(), (*v).into()))
                .collect(),
        ));
        Ok(Answer {
            status: self.status,
            headers: vec![],
            body: self.body.clone(),
        })
    }
    fn get_bearer(&self, _: &str, _: &Secret) -> Result<Answer, String> {
        Err("not used".into())
    }
}

fn secret() -> Secret {
    Secret::new(b"client-secret-xyz".to_vec())
}

#[test]
fn asks_for_exactly_the_mirror_scopes_with_the_client_credentials_grant() {
    let f = Fake::new(
        200,
        r#"{"access_token":"lin_app_1","token_type":"Bearer","expires_in":2592000,"scope":"read,write,app:assignable,app:mentionable"}"#,
    );
    let t = mint(
        &f,
        "https://linear.test/oauth/token",
        "cid",
        &secret(),
        1000,
    )
    .unwrap();
    assert_eq!(t.access.expose(), "lin_app_1");
    assert_eq!(t.expires_at, Some(1000 + 2_592_000));
    let seen = f.seen.borrow();
    let form = &seen[0].1;
    let get = |k: &str| form.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str());
    assert_eq!(get("grant_type"), Some("client_credentials"));
    assert_eq!(
        get("scope"),
        Some("read,write,app:assignable,app:mentionable")
    );
    assert_eq!(get("client_id"), Some("cid"));
}

#[test]
fn ls29_an_answer_granting_an_extra_scope_is_refused_and_names_it() {
    let f = Fake::new(
        200,
        r#"{"access_token":"lin_app_1","expires_in":10,"scope":"read write admin app:assignable app:mentionable"}"#,
    );
    let e = mint(&f, "https://linear.test/oauth/token", "cid", &secret(), 0).unwrap_err();
    assert!(e.contains("admin") && e.contains("not kept"), "{e}");
    assert!(
        !e.contains("lin_app_1"),
        "the token must not appear in the error"
    );
}

#[test]
fn ls29_an_answer_that_hides_its_scopes_or_grants_too_few_is_refused() {
    let none = Fake::new(200, r#"{"access_token":"lin_app_1"}"#);
    assert!(
        mint(&none, "u", "cid", &secret(), 0)
            .unwrap_err()
            .contains("didn't say")
    );
    let few = Fake::new(200, r#"{"access_token":"lin_app_1","scope":"read"}"#);
    let e = mint(&few, "u", "cid", &secret(), 0).unwrap_err();
    assert!(e.contains("write") && e.contains("app:assignable"), "{e}");
}

#[test]
fn ls29_errors_never_carry_the_secret() {
    let f = Fake::new(401, r#"{"error":"invalid_client"}"#);
    let e = mint(&f, "u", "cid", &secret(), 0).unwrap_err();
    assert!(e.contains("401") && e.contains("invalid_client"), "{e}");
    assert!(!e.contains("client-secret-xyz"));
}

#[test]
fn needs_a_client_id_and_a_secret() {
    let f = Fake::new(200, "{}");
    assert!(mint(&f, "u", " ", &secret(), 0).is_err());
    assert!(mint(&f, "u", "cid", &Secret::new(vec![]), 0).is_err());
    assert!(f.seen.borrow().is_empty(), "nothing is sent without both");
}

#[test]
fn the_mirror_scopes_never_include_admin() {
    assert!(!MIRROR_SCOPES.contains(&"admin"));
    assert!(check_granted(MIRROR_SCOPES, &["read".into()]).is_err());
}
