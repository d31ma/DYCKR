#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum RouteAccess {
    #[default]
    Missing,
    Public,
    SignedIn,
    Allow(Vec<String>),
}

impl RouteAccess {
    #[must_use]
    pub fn or_class(self, class: &Self) -> Self {
        self.chosen_over(class)
    }

    #[must_use]
    pub fn is_missing(&self) -> bool {
        *self == Self::Missing
    }

    #[must_use]
    pub fn is_public(&self) -> bool {
        *self == Self::Public
    }

    #[must_use]
    pub fn needs_identity(&self) -> bool {
        self.asks_for_identity()
    }

    #[must_use]
    pub fn roles(&self) -> &[String] {
        self.allowed_roles()
    }

    fn chosen_over(self, class: &Self) -> Self {
        if self.is_missing() {
            return class.clone();
        }
        self
    }

    fn asks_for_identity(&self) -> bool {
        matches!(self, Self::SignedIn | Self::Allow(_))
    }

    fn allowed_roles(&self) -> &[String] {
        match self {
            Self::Allow(roles) => roles,
            _ => &[],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::RouteAccess;

    #[test]
    fn a_public_route_is_public() {
        assert!(RouteAccess::Public.is_public());
    }

    #[test]
    fn a_route_without_access_is_not_public() {
        assert!(!RouteAccess::Missing.is_public());
    }

    #[test]
    fn a_signed_in_route_is_not_public() {
        assert!(!RouteAccess::SignedIn.is_public());
    }

    #[test]
    fn a_route_for_named_roles_is_not_public() {
        assert!(!RouteAccess::Allow(vec!["admin".to_owned()]).is_public());
    }
}
