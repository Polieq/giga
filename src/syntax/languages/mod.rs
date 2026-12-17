use std::path::Path;
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Language {
    Plain,
    Python,
    JavaScript,
    TypeScript,
    Rust,
    Bash,
    C,
    Cpp,
    CSharp,
    Java,
    Kotlin,
    Go,
    Ruby,
    Lua,
    Php,
    Sql,
    Json,
    Toml,
    Yaml,
    Css,
    Html,
    Xml,
    Markdown,
}
impl Language {
    pub fn detect(path: &Path) -> Self {
        match path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase()
            .as_str()
        {
            "py" | "pyw" => Self::Python,
            "js" | "mjs" | "cjs" | "jsx" => Self::JavaScript,
            "ts" | "tsx" | "mts" | "cts" => Self::TypeScript,
            "rs" => Self::Rust,
            "sh" | "bash" => Self::Bash,
            "c" | "h" => Self::C,
            "cc" | "cpp" | "cxx" | "hpp" | "hxx" | "hh" => Self::Cpp,
            "cs" => Self::CSharp,
            "java" => Self::Java,
            "kt" | "kts" => Self::Kotlin,
            "go" => Self::Go,
            "rb" => Self::Ruby,
            "lua" => Self::Lua,
            "php" | "phtml" => Self::Php,
            "sql" => Self::Sql,
            "json" | "jsonl" => Self::Json,
            "toml" => Self::Toml,
            "yaml" | "yml" => Self::Yaml,
            "css" => Self::Css,
            "html" | "htm" => Self::Html,
            "xml" | "svg" => Self::Xml,
            "md" | "markdown" => Self::Markdown,
            _ => Self::Plain,
        }
    }
    pub fn keyword(self, w: &str) -> bool {
        let js = "async await break case catch class const continue debugger default delete do else export extends false finally for from function if import in instanceof let new null of return static super switch this throw true try typeof undefined var void while with yield";
        let words = match self {
            Self::Python => {
                "and as assert async await break class continue def del elif else except False finally for from global if import in is lambda None nonlocal not or pass raise return True try while with yield match case"
            }
            Self::Rust => {
                "as async await break const continue crate dyn else enum extern false fn for if impl in let loop match mod move mut pub ref return self Self static struct super trait true type unsafe use where while"
            }
            Self::Bash => {
                "if then else elif fi case esac for select while until do done in function time local export readonly return echo exit source"
            }
            Self::JavaScript => js,
            Self::TypeScript => {
                if js.split_whitespace().any(|x| x == w) {
                    return true;
                }
                "type interface enum implements namespace declare public private protected readonly abstract string number boolean any unknown never keyof as satisfies"
            }
            Self::C => {
                "auto break case char const continue default do double else enum extern float for goto if inline int long register restrict return short signed sizeof static struct switch typedef union unsigned void volatile while bool true false NULL include define ifdef ifndef endif pragma"
            }
            Self::Cpp => {
                "alignas alignof asm auto bool break case catch char class const constexpr consteval continue decltype default delete do double else enum explicit export extern false float for friend if inline int long mutable namespace new noexcept nullptr operator override private protected public return short signed sizeof static struct switch template this throw true try typedef typename union unsigned using virtual void volatile while include define ifdef ifndef endif pragma"
            }
            Self::CSharp => {
                "abstract as async await base bool break byte case catch char class const continue decimal default delegate do double else enum event explicit extern false finally fixed float for foreach if in int interface internal is lock long namespace new null object operator out override params private protected public readonly record ref return sealed short static string struct switch this throw true try typeof uint unsafe using var virtual void while yield"
            }
            Self::Java => {
                "abstract assert boolean break byte case catch char class const continue default do double else enum extends false final finally float for if implements import instanceof int interface long native new null package private protected public record return short static super switch synchronized this throw throws transient true try var void volatile while"
            }
            Self::Kotlin => {
                "as break class continue do else false for fun if in interface is null object package return super this throw true try typealias typeof val var when while by catch constructor data enum finally import init internal open override private protected public suspend"
            }
            Self::Go => {
                "break case chan const continue default defer else fallthrough for func go goto if import interface map package range return select struct switch type var nil true false int string bool"
            }
            Self::Ruby => {
                "alias and begin break case class def defined do else elsif end ensure false for if in module next nil not or redo rescue retry return self super then true undef unless until when while yield require"
            }
            Self::Lua => {
                "and break do else elseif end false for function goto if in local nil not or repeat return then true until while"
            }
            Self::Php => {
                "abstract array as break case catch class const continue declare default do echo else elseif empty endfor endforeach endif endwhile enum extends false final finally fn for foreach function global if implements include instanceof interface namespace new null print private protected public require return static switch throw trait true try use while yield"
            }
            Self::Sql => {
                "select distinct from where and or not like as group by order having limit offset asc desc insert into values update set delete create replace alter drop index table view database primary key foreign references constraint unique default join inner outer left right full on union all in exists is null true false count sum min max case when then else end between with recursive returning begin commit rollback int integer text varchar boolean"
            }
            Self::Json => "true false null",
            Self::Toml => "true false inf nan",
            Self::Yaml => "true false null yes no on off",
            Self::Css => {
                "important inherit auto none block flex grid inline absolute relative fixed var"
            }
            Self::Plain | Self::Html | Self::Xml | Self::Markdown => return false,
        };
        words.split_ascii_whitespace().any(|x| {
            if matches!(self, Self::Sql | Self::Yaml) {
                x.eq_ignore_ascii_case(w)
            } else {
                x == w
            }
        })
    }
}

impl std::fmt::Display for Language {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Cpp => "C++",
            Self::CSharp => "C#",
            Self::Php => "PHP",
            Self::Sql => "SQL",
            Self::Json => "JSON",
            Self::Toml => "TOML",
            Self::Yaml => "YAML",
            Self::Css => "CSS",
            Self::Html => "HTML",
            Self::Xml => "XML",
            _ => return write!(f, "{self:?}"),
        })
    }
}
