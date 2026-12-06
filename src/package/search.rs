//! Source-dispatched package search.

use super::models::{Package, PackageSource};
use super::{aur, flatpak, pacman, validate_query};
use crate::errors::RavenError;

/// Searches a package source after validating that `query` is nonblank.
///
/// Local archives are opened by path rather than searched, so a valid local
/// search returns an empty result set.
pub fn search(
    source: PackageSource,
    query: &str,
    aur_helper: &str,
) -> Result<Vec<Package>, RavenError> {
    let query = validate_query(query)?;
    match source {
        PackageSource::Official => pacman::search(query),
        PackageSource::Aur => aur::search(query, aur_helper),
        PackageSource::Flatpak => flatpak::search(query),
        PackageSource::Local => Ok(Vec::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_the_query_before_dispatching() {
        let error = search(PackageSource::Official, " \n", "yay")
            .expect_err("blank query must not invoke pacman");
        assert!(matches!(error, RavenError::Configuration(_)));
    }

    #[test]
    fn local_search_is_an_empty_operation() {
        let results = search(PackageSource::Local, "demo", "yay").expect("local search");
        assert!(results.is_empty());
    }
}
