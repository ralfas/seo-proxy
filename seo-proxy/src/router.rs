use crate::config::{Config, Rule};
use matchit::Router;

pub struct RuleRouter {
    router: Router<Rule>,
}

impl RuleRouter {
    pub fn new(config: Config) -> Self {
        let mut router = Router::new();
        for rule in config.rules {
            router.insert(rule.uri_pattern.clone(), rule).unwrap();
        }
        RuleRouter { router }
    }

    pub fn match_rule(&self, path: &str) -> Option<&Rule> {
        self.router.at(path).ok().map(|m| m.value)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Rule;

    #[test]
    fn test_rule_router() {
        let rules = vec![
            Rule {
                uri_pattern: "/".to_string(),
                selector: "h1".to_string(),
                new_content: "Home".to_string(),
            },
            Rule {
                uri_pattern: "/page1".to_string(),
                selector: "h1".to_string(),
                new_content: "Page 1".to_string(),
            },
            Rule {
                uri_pattern: "/posts/{id}".to_string(),
                selector: "h1".to_string(),
                new_content: "Post".to_string(),
            },
            Rule {
                uri_pattern: "/files/{*path}".to_string(),
                selector: "h1".to_string(),
                new_content: "File".to_string(),
            },
        ];
        let config = Config { rules };
        let router = RuleRouter::new(config);

        // Test matches
        assert_eq!(router.match_rule("/").map(|r| &r.new_content), Some(&"Home".to_string()));
        assert_eq!(router.match_rule("/page1").map(|r| &r.new_content), Some(&"Page 1".to_string()));
        assert_eq!(router.match_rule("/posts/123").map(|r| &r.new_content), Some(&"Post".to_string()));
        assert_eq!(router.match_rule("/files/some/path").map(|r| &r.new_content), Some(&"File".to_string()));

        // Test no match
        assert!(router.match_rule("/notfound").is_none());
        assert!(router.match_rule("/posts").is_none());
        assert!(router.match_rule("/files").is_none());
    }
}