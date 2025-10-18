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

    fn create_test_router() -> RuleRouter {
        let rules = vec![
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
            Rule {
                uri_pattern: "/".to_string(),
                selector: "h1".to_string(),
                new_content: "Home".to_string(),
            },
        ];
        let config = Config { rules };
        RuleRouter::new(config)
    }

    #[test]
    fn test_router_matches() {
        let router = create_test_router();

        // Test exact match for /
        let rule = router.match_rule("/").expect("should match '/'");
        assert_eq!(rule.new_content, "Home");

        // Test another exact match
        let rule = router.match_rule("/page1").expect("should match '/page1'");
        assert_eq!(rule.new_content, "Page 1");

        // Test param match
        let rule = router
            .match_rule("/posts/abc")
            .expect("should match '/posts/abc'");
        assert_eq!(rule.new_content, "Post");

        // Test wildcard match
        let rule = router
            .match_rule("/files/a/b/c")
            .expect("should match '/files/a/b/c'");
        assert_eq!(rule.new_content, "File");
    }

    #[test]
    fn test_router_no_match() {
        let router = create_test_router();

        // Test no match
        assert!(router.match_rule("/nonexistent").is_none());
    }
}