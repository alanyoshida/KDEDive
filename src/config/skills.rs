//! Skills: named instructions the model opens when a request calls for one.
//! Some come with KDEDive; the user adds more in `skills/` of the config folder.
use std::path::Path;

pub const DIR: &str = "skills";
const BUNDLED: [&str; 1] = [include_str!("skills/planejamento.md")];
/// Enough for real guidance, too little to crowd out the conversation.
const BODY_LIMIT: usize = 8 * 1024;
const DESCRIPTION_LIMIT: usize = 200;
const MAX_SKILLS: usize = 32;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Skill {
    pub name: String,
    pub description: String,
    pub body: String,
}

fn parse(text: &str) -> Option<Skill> {
    let text = text.replace("\r\n", "\n");
    let (header, body) = text.strip_prefix("---\n")?.split_once("\n---\n")?;
    let field = |key: &str| {
        header
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(':'))
            .map(str::trim)
            .filter(|value| !value.is_empty())
    };
    let mut end = body.len().min(BODY_LIMIT);
    while !body.is_char_boundary(end) {
        end -= 1;
    }
    let body = body[..end].trim();
    (!body.is_empty()).then_some(Skill {
        name: field("name")?.to_owned(),
        description: field("description")?
            .chars()
            .take(DESCRIPTION_LIMIT)
            .collect(),
        body: body.to_owned(),
    })
}

/// The bundled skills and the user's, read on every use so edits apply at once.
/// A user's skill replaces a bundled one of the same name.
pub fn all(config_dir: Option<&Path>) -> Vec<Skill> {
    let mut files: Vec<_> = config_dir
        .and_then(|dir| std::fs::read_dir(dir.join(DIR)).ok())
        .into_iter()
        .flatten()
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|ext| ext == "md"))
        .collect();
    files.sort();
    let own = files
        .iter()
        .filter_map(|path| parse(&std::fs::read_to_string(path).ok()?));
    let mut skills: Vec<Skill> = Vec::new();
    for skill in own.chain(BUNDLED.iter().filter_map(|text| parse(text))) {
        if skills.len() < MAX_SKILLS && skills.iter().all(|s| s.name != skill.name) {
            skills.push(skill);
        }
    }
    skills
}

/// What the model is told it can open.
pub fn index(skills: &[Skill]) -> String {
    let mut text = String::from(
        "Skills (when one fits the request, call open_skill with its name before acting):",
    );
    for skill in skills {
        text.push_str(&format!("\n- {}: {}", skill.name, skill.description));
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_users_skills_join_the_bundled_ones_and_win_by_name() {
        assert_eq!(all(None).len(), BUNDLED.len());
        let dir = tempfile::tempdir().unwrap();
        let own = dir.path().join(DIR);
        std::fs::create_dir(&own).unwrap();
        let write = |file: &str, text: &str| std::fs::write(own.join(file), text).unwrap();
        write(
            "kde.md",
            "---\nname: kde\ndescription: Janelas\n---\nAbra o System Settings.\n",
        );
        write(
            "meu.md",
            "---\nname: planejamento\ndescription: Meu\n---\nDo meu jeito.\n",
        );
        write("sem-cabecalho.md", "só texto");
        write("notas.txt", "---\nname: x\ndescription: y\n---\nz\n");
        let skills = all(Some(dir.path()));
        let names: Vec<_> = skills.iter().map(|s| s.name.as_str()).collect();
        assert_eq!(names, ["kde", "planejamento"]);
        assert_eq!(skills[1].body, "Do meu jeito.");
        assert!(index(&skills).contains("\n- kde: Janelas"));
    }
}
