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