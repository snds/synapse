//! The git adapter: a `git-repo` source read through a read-only checkout in the cache, at the
//! source's `ref` (its default branch when none). The listing records the commit it was read at.
//! Items are found by the [`crate::scan`].

use std::path::Path;

use sy_model::sources::Source;

use crate::scan::{Options, scan};
use crate::tree::{self, Where};
use crate::{Connector, Context, Error, Fetched, Item, Listing};

pub struct Git;

const FORMAT: &str = "git";

/// The source's checkout, brought up to date.
pub(crate) fn open(
    source: &Source,
    cx: &Context,
    format: &'static str,
) -> Result<tree::Checkout, Error> {
    match Where::of(&source.location, cx).map_err(|e| Error::new(format, e))? {
        Where::Git(url) => {
            tree::checkout(&url, source.git_ref.as_deref(), cx).map_err(|e| Error::new(format, e))
        }
        Where::Folder(p) => Err(Error::new(
            format,
            format!("{} isn't a git repository", p.display()),
        )),
    }
}

impl Connector for Git {
    fn format(&self) -> &'static str {
        FORMAT
    }

    fn list(&self, source: &Source, cx: &Context) -> Result<Listing, Error> {
        let co = open(source, cx, FORMAT)?;
        let found = scan(
            &co.root,
            ".",
            &Options {
                plugins: true,
                ..Options::default()
            },
        );
        Ok(Listing {
            source: source.id.clone(),
            kind: source.kind,
            format: FORMAT,
            commit: Some(co.commit),
            version: None,
            items: found.items,
            notes: found.notes,
        })
    }

    fn fetch(
        &self,
        source: &Source,
        item: &Item,
        cx: &Context,
        dest: &Path,
    ) -> Result<Fetched, Error> {
        let co = open(source, cx, FORMAT)?;
        let (path, hash) = tree::copy_item(&co.root, item.bytes_at(), dest, &source.id)
            .map_err(|e| Error::new(FORMAT, e))?;
        Ok(Fetched {
            path,
            hash,
            commit: Some(co.commit),
            version: None,
        })
    }
}
