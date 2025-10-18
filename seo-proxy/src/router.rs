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
                uri_pattern: "/files/*".to_string(),
                selector: "h1".to_string(),
                new_content: "File".to_string(),
            },
        ];
        let config = Config { rules };
        RuleRouter::new(config)
    }


    #[test]
    fn test_router_no_match() {
        let router = create_test_router();

        // Test no match
        assert!(router.match_rule("/nonexistent").is_none());
    }
}