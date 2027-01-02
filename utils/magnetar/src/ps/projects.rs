//! The folders whose programs count, and which of them a path lies in.

use anyhow::{Result, bail};
use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use toolkit_core::library::read_entries;
use toolkit_core::paths::{is_reparse_or_symlink, norm_key, strip_verbatim};
use toolkit_core::projects::{library_json, projects_dir};

#[derive(Debug, Clone)]
pub struct Project {
    /// What people type: `group/name` from the library, otherwise the name of the folder.
    pub id: String,
    pub name: String,
    /// The folder in comparable form, and once more as Windows resolves it when a link leads there.
    keys: Vec<String>,
}

impl Project {
    /// The folder with forward slashes, in lower case.
    pub fn folder(&self) -> &str {
        &self.keys[0]
    }
}

#[derive(Debug, Default)]
pub struct Projects {
    list: Vec<Project>,
    /// Answers for paths that had to be resolved first.
    resolved: RefCell<HashMap<String, Option<usize>>>,
}

impl Projects {
    /// The projects of the library, those beside them that are not in it yet, the Vibemaxxer
    /// repository, and the repository of the current folder.
    pub fn load(library: Option<&Path>) -> Self {
        let mut projects = Self::default();
        let library = library.map(Path::to_path_buf).or_else(library_json);
        for entry in library.iter().flat_map(|file| read_entries(file)) {
            let id = entry.raw["id"].as_str().unwrap_or(&entry.name).to_string();
            projects.add(id, entry.name, &entry.path);
        }
        for (id, folder) in folders_in(&projects_dir()) {
            projects.add_new(id, &folder);
        }
        let here = std::env::current_dir().ok();
        let here = here.and_then(|dir| repository_of(&dir));
        for folder in [vibemaxxer_repo(), here].into_iter().flatten() {
            projects.add_new(folder_name(&folder), &folder);
        }
        projects
    }

    fn add(&mut self, id: String, name: String, folder: &Path) -> usize {
        let mut keys = vec![norm_key(folder)];
        if let Ok(real) = fs::canonicalize(folder) {
            keys.push(norm_key(&real));
            keys.dedup();
        }
        self.resolved.borrow_mut().clear();
        self.list.push(Project { id, name, keys });
        self.list.len() - 1
    }

    /// Adds a folder unless it is a known project.
    fn add_new(&mut self, id: String, folder: &Path) -> usize {
        let key = norm_key(folder);
        match self.list.iter().position(|p| p.keys.contains(&key)) {
            Some(known) => known,
            None => self.add(id.clone(), id, folder),
        }
    }

    pub fn get(&self, index: usize) -> &Project {
        &self.list[index]
    }

    /// The project a path lies in; of two nested ones, the inner one.
    pub fn locate(&self, path: &str) -> Option<usize> {
        let key = norm_key(Path::new(path));
        self.find(&key).or_else(|| self.find_resolved(path, key))
    }

    /// The same for a path that cannot lead through a link, such as that of a running program.
    pub fn find(&self, key: &str) -> Option<usize> {
        let depth = |project: &Project| {
            let around = project.keys.iter().filter(|folder| is_inside(key, folder));
            around.map(String::len).max()
        };
        let found = self.list.iter().enumerate();
        found
            .filter_map(|(index, project)| Some((depth(project)?, index)))
            .max()
            .map(|(_, index)| index)
    }

    /// Links are rare, so a path is resolved only if it is on the drive of a project.
    fn find_resolved(&self, path: &str, key: String) -> Option<usize> {
        let drive = key.get(..3).filter(|d| d.ends_with(":/"))?;
        let mut keys = self.list.iter().flat_map(|p| &p.keys);
        if !keys.any(|folder| folder.starts_with(drive)) {
            return None;
        }
        if let Some(known) = self.resolved.borrow().get(&key) {
            return *known;
        }
        let real = fs::canonicalize(path).ok();
        let found = real.and_then(|real| self.find(&norm_key(&real)));
        self.resolved.borrow_mut().insert(key, found);
        found
    }

    /// The projects somebody means by an id, a name or a folder. A folder can hold several.
    pub fn select(&mut self, wanted: &str) -> Result<Vec<usize>> {
        let key = norm_key(Path::new(wanted));
        let last_part = |id: &str| id.rsplit(['/', '\\']).next().map(str::to_lowercase);
        let by_id = self.matching(|p| norm_key(Path::new(&p.id)) == key);
        let by_name = self.matching(|p| {
            p.name.to_lowercase() == wanted.to_lowercase() || last_part(&p.id) == Some(key.clone())
        });
        for found in [by_id, by_name] {
            if found.len() > 1 {
                bail!(
                    "Several projects are called {wanted}. Use the id: {}",
                    self.ids(&found)
                );
            }
            if !found.is_empty() {
                return Ok(found);
            }
        }

        let folder = [PathBuf::from(wanted), projects_dir().join(wanted)]
            .into_iter()
            .find(|path| path.is_dir());
        let Some(folder) = folder else {
            let similar = self.matching(|p| {
                let wanted = wanted.to_lowercase();
                p.id.to_lowercase().contains(&wanted) || p.name.to_lowercase().contains(&wanted)
            });
            match similar.as_slice() {
                [] => bail!(
                    "No project or folder is called {wanted}. `dyson list` shows the projects"
                ),
                some => bail!(
                    "No project or folder is called {wanted}. Did you mean {}?",
                    self.ids(&some[..some.len().min(5)])
                ),
            }
        };
        let folder = strip_verbatim(fs::canonicalize(folder)?);
        let own = self.add_new(folder_name(&folder), &folder);
        let key = norm_key(&folder);
        let inside = |p: &Project| p.keys.iter().any(|k| *k != key && is_inside(k, &key));
        let mut selected = vec![own];
        selected.extend(self.matching(inside));
        Ok(selected)
    }

    fn matching(&self, test: impl Fn(&Project) -> bool) -> Vec<usize> {
        let all = self.list.iter().enumerate();
        all.filter(|(_, p)| test(p)).map(|(i, _)| i).collect()
    }

    fn ids(&self, indexes: &[usize]) -> String {
        let ids: Vec<&str> = indexes.iter().map(|&i| self.list[i].id.as_str()).collect();
        ids.join(", ")
    }

    /// Why the programs of this selection must not be stopped together, if so.
    pub fn stop_problem(&self, selected: &[usize]) -> Option<String> {
        let [only] = selected else {
            let some: Vec<usize> = selected.iter().copied().skip(1).take(3).collect();
            let some = self.ids(&some);
            return Some(format!(
                "That folder holds several projects. Name one, such as {some}"
            ));
        };
        let project = self.get(*only);
        let too_wide = project.keys.iter().any(|folder| is_too_wide(folder));
        too_wide.then(|| format!("{} is not the folder of one project", project.id))
    }

    #[cfg(test)]
    pub fn for_test(list: &[(&str, &str)]) -> Self {
        let mut projects = Self::default();
        for (id, folder) in list {
            projects.add(id.to_string(), format!("The {id}"), Path::new(folder));
        }
        projects
    }
}

/// True for a folder around the user's own folder, and for places where programs are installed.
fn is_too_wide(folder: &str) -> bool {
    let var = |name: &str| std::env::var_os(name).map(|v| norm_key(Path::new(&v)));
    let installed = [
        var("SystemRoot"),
        var("ProgramFiles"),
        var("ProgramFiles(x86)"),
        var("ProgramData"),
        var("APPDATA"),
        var("LOCALAPPDATA").map(|dir| dir + "/programs"),
        var("LOCALAPPDATA").map(|dir| dir + "/microsoft"),
    ];
    let home = var("USERPROFILE").or_else(|| var("HOME"));
    folder.ends_with(':')
        || home.is_some_and(|home| is_inside(&home, folder))
        || installed
            .iter()
            .flatten()
            .any(|dir| is_inside(folder, dir) || is_inside(dir, folder))
}

/// Both in comparable form. A folder is inside itself.
fn is_inside(path: &str, folder: &str) -> bool {
    path.strip_prefix(folder)
        .is_some_and(|rest| !folder.is_empty() && (rest.is_empty() || rest.starts_with('/')))
}

/// The projects in `<root>/<group>/`, and repositories that lie directly in `root`.
fn folders_in(root: &Path) -> Vec<(String, PathBuf)> {
    let mut found = Vec::new();
    for group in subfolders(root) {
        let group_name = folder_name(&group);
        if group.join(".git").exists() {
            found.push((group_name, group));
            continue;
        }
        for project in subfolders(&group) {
            found.push((format!("{group_name}/{}", folder_name(&project)), project));
        }
    }
    found
}

fn subfolders(dir: &Path) -> Vec<PathBuf> {
    let entries = fs::read_dir(dir).into_iter().flatten().flatten();
    entries
        .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
        .filter(|e| {
            e.metadata()
                .is_ok_and(|m| m.is_dir() && !is_reparse_or_symlink(&m))
        })
        .map(|e| e.path())
        .collect()
}

fn folder_name(folder: &Path) -> String {
    let name = folder.file_name().unwrap_or(folder.as_os_str());
    name.to_string_lossy().into_owned()
}

fn repository_of(dir: &Path) -> Option<PathBuf> {
    let found = dir.ancestors().find(|dir| dir.join(".git").exists());
    found.map(Path::to_path_buf)
}

/// Its installer notes where the repository is, because it is not in the library.
fn vibemaxxer_repo() -> Option<PathBuf> {
    let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME"))?;
    let note = Path::new(&home).join(".vibemaxxer").join("source.json");
    let note: serde_json::Value = serde_json::from_str(&fs::read_to_string(note).ok()?).ok()?;
    Some(PathBuf::from(note["repo"].as_str()?)).filter(|repo| repo.is_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> Projects {
        Projects::for_test(&[
            ("web/shop", "C:/Projects/web/shop"),
            ("web/shop-admin", "C:/Projects/web/shop-admin"),
            ("web/shop/api", "C:/Projects/web/shop/api"),
            ("games/shop", "D:/Games and more/shop"),
        ])
    }

    #[test]
    fn a_path_belongs_to_the_innermost_project_around_it() {
        let projects = sample();
        let id = |path: &str| projects.locate(path).map(|i| projects.get(i).id.as_str());
        for (path, want) in [
            (r"C:\Projects\web\shop\server.js", Some("web/shop")),
            (r"c:\PROJECTS\Web\Shop", Some("web/shop")),
            (r"C:\Projects\web\shop\", Some("web/shop")),
            ("C:/Projects/web/shop-admin/a.js", Some("web/shop-admin")),
            ("C:/Projects/web/shop-old/a.js", None),
            ("C:/Projects/web/shop/api/src/a.js", Some("web/shop/api")),
            ("C:/Projects/web/shop/apis/a.js", Some("web/shop")),
            (r"D:\Games and more\shop\a.exe", Some("games/shop")),
            ("C:/Projects/web", None),
            ("", None),
        ] {
            assert_eq!(id(path), want, "{path}");
        }
    }

    #[test]
    fn a_project_is_found_by_id_name_or_folder_name() {
        let mut projects = sample();
        for wanted in [
            "web/shop-admin",
            r"WEB\Shop-Admin",
            "shop-admin",
            "the web/shop-admin",
        ] {
            assert_eq!(projects.select(wanted).unwrap(), [1], "{wanted}");
        }
        let error = |projects: &mut Projects, wanted: &str| {
            projects.select(wanted).unwrap_err().to_string()
        };
        assert!(error(&mut projects, "shop").contains("web/shop, games/shop"));
        assert!(error(&mut projects, "admin").contains("Did you mean web/shop-admin?"));
        assert!(error(&mut projects, "bakery").contains("dyson list"));
    }

    #[test]
    fn a_folder_selects_the_projects_inside_it_but_cannot_be_stopped() {
        let tmp = tempfile::tempdir().unwrap();
        let root = tmp.path().join("my folder");
        for dir in ["one/src", "two"] {
            fs::create_dir_all(root.join(dir)).unwrap();
        }
        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        let (one, two) = (text(root.join("one")), text(root.join("two")));
        let mut projects = Projects::for_test(&[("one", &one), ("two", &two)]);

        assert_eq!(projects.select(&one).unwrap(), [0]);
        assert_eq!(projects.stop_problem(&[0]), None);
        let all = projects.select(&text(root.clone())).unwrap();
        assert_eq!(all, [2, 0, 1]);
        assert!(projects.stop_problem(&all).unwrap().contains("one, two"));

        // A folder inside a project stands for itself.
        let src = projects.select(&text(root.join("one/src"))).unwrap();
        assert_eq!(src.len(), 1);
        assert_eq!(projects.get(src[0]).id, "src");
        let file = text(root.join("one/src/a.js"));
        assert_eq!(projects.locate(&file), Some(src[0]));
    }

    #[test]
    fn folders_of_windows_and_of_the_user_cannot_be_stopped() {
        let var = |name: &str| norm_key(Path::new(&std::env::var_os(name).unwrap()));
        let home = var("USERPROFILE");
        for folder in [
            "c:".to_string(),
            var("SystemRoot"),
            var("ProgramFiles") + "/nodejs",
            home.clone(),
            home.rsplit_once('/').unwrap().0.to_string(),
            var("LOCALAPPDATA") + "/programs/t3code",
            var("LOCALAPPDATA"),
        ] {
            assert!(is_too_wide(&folder), "{folder}");
        }
        for folder in [
            home + "/downloads/projects/web/shop",
            "d:/work/shop".to_string(),
        ] {
            assert!(!is_too_wide(&folder), "{folder}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_path_through_a_link_leads_to_the_project() {
        let tmp = tempfile::tempdir().unwrap();
        let real = tmp.path().join("new place/shop");
        fs::create_dir_all(&real).unwrap();
        fs::write(real.join("a.js"), "").unwrap();
        let link = tmp.path().join("old place");
        let made = std::process::Command::new("cmd")
            .args(["/d", "/c", "mklink", "/J"])
            .arg(&link)
            .arg(tmp.path().join("new place"))
            .output()
            .unwrap();
        assert!(made.status.success());

        let text = |path: PathBuf| path.to_string_lossy().into_owned();
        let through_link = text(link.join("shop").join("a.js"));
        let direct = text(real.join("a.js"));
        for folder in [text(real.clone()), text(link.join("shop"))] {
            let projects = Projects::for_test(&[("shop", &folder)]);
            assert_eq!(projects.locate(&through_link), Some(0), "{folder}");
            assert_eq!(projects.locate(&direct), Some(0), "{folder}");
        }
    }

    #[test]
    fn projects_that_are_not_in_the_library_are_found_by_folder() {
        let tmp = tempfile::tempdir().unwrap();
        for dir in ["web/shop/src", "web/.hidden", "alone/.git", "alone/src"] {
            fs::create_dir_all(tmp.path().join(dir)).unwrap();
        }
        fs::write(tmp.path().join("library.json"), "{}").unwrap();
        let mut ids: Vec<String> = folders_in(tmp.path()).into_iter().map(|p| p.0).collect();
        ids.sort();
        assert_eq!(ids, ["alone", "web/shop"]);
    }
}
