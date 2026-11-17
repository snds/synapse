//! The local-folder adapter: a `git-repo` source whose location is a local folder that isn't a
//! repository. It is read in place, with no copy; nothing is ever written there. The listing has
//! no commit, so an item adopted from it is pinned by its hash alone. Items are found by the
//! [`crate::scan`].

use std::path::{Path, PathBuf};

use sy_model::sources::Source;

use crate::scan::{Options, scan};
use crate::tree::{self, Where};
use crate::{Connector, Context, Error, Fetched, Item, Listing};

pub struct Folder;

const FORMAT: &str = "folder";

fn root(source: &Source, cx: &Context) -> Result<PathBuf, Error> {
    match Where::of(&source.location, cx).map_err(|e| Error::new(FORMAT, e))? {
        Where::Folder(p) => Ok(p),
        Where::Git(_) => Err(Error::new(
            FORMAT,
            format!("{} is a git repository; it is read as one", source.location),
        )),
    }
}

impl Connector for Folder {
    fn format(&self) -> &'static str {
        FORMAT
    }

    fn list(&self, source: &Source, cx: &Context) -> Result<Listing, Error> {
        let root = root(source, cx)?;
        let found = scan(
            &root,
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
            commit: None,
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
        let root = root(source, cx)?;
        let (path, hash) = tree::copy_item(&root, item.bytes_at(), dest, &source.id)
            .map_err(|e| Error::new(FORMAT, e))?;
        Ok(Fetched {
            path,
            hash,
            commit: None,
            version: None,
        })
    }
}
