//! Single-buffer OpenUSD asset resolver for HST's in-memory `hst_sm4.usda` stage.

use std::{
    borrow::Cow,
    io::{self, Cursor},
    time::SystemTime,
};

use openusd::ar::{Asset, AssetBuffer, ResolvedPath, Resolver};

#[derive(Clone)]
pub(super) struct SingleBufferUsdResolver {
    pub(super) identifier: String,
    pub(super) bytes: AssetBuffer,
}

impl Resolver for SingleBufferUsdResolver {
    fn create_identifier(&self, asset_path: &str, _anchor: Option<&ResolvedPath>) -> String {
        asset_path
            .trim_start_matches("./")
            .trim_start_matches('/')
            .to_owned()
    }

    fn resolve(&self, asset_path: &str) -> Option<ResolvedPath> {
        let norm = asset_path.trim_start_matches("./").trim_start_matches('/');
        (norm == self.identifier || asset_path.ends_with(&self.identifier))
            .then(|| ResolvedPath::new(self.identifier.clone()))
    }

    fn resolve_for_new_asset(&self, asset_path: &str) -> Option<ResolvedPath> {
        self.resolve(asset_path)
    }

    fn open_asset(&self, resolved_path: &ResolvedPath) -> io::Result<Box<dyn Asset>> {
        if resolved_path.to_string_lossy() == self.identifier {
            Ok(Box::new(Cursor::new(self.bytes.clone())))
        } else {
            Err(io::Error::new(
                io::ErrorKind::NotFound,
                format!("missing embedded USD asset '{}'", resolved_path.display()),
            ))
        }
    }

    fn in_memory_identifier<'a>(&self, asset_path: &'a str) -> Cow<'a, str> {
        Cow::Borrowed(asset_path)
    }

    fn get_modification_timestamp(
        &self,
        _asset_path: &str,
        _resolved_path: &ResolvedPath,
    ) -> Option<SystemTime> {
        None
    }

    fn identity(&self) -> String {
        "hst-embedded-usd".to_owned()
    }
}
