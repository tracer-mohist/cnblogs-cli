use const_format::formatcp;

pub(crate) const BLOG_BACKEND: &str = "https://i.cnblogs.com/api";
pub(crate) const OPENAPI: &str = "https://api.cnblogs.com/api";
pub(crate) const OAUTH: &str = "https://oauth.cnblogs.com";
/// `MetaWeblog` XML-RPC base (`/{blogApp}` appended by callers).
pub(crate) const METAWEBLOG: &str = "https://rpc.cnblogs.com/metaweblog";

pub(crate) const USER: &str = formatcp!("{}/users", OPENAPI);
pub(crate) const USER_FOLLOWERS: &str = formatcp!("{}/followers", USER);
pub(crate) const USER_FOLLOWING: &str = formatcp!("{}/following", USER);
pub(crate) const STATUS: &str = formatcp!("{}/statuses/", OPENAPI);
pub(crate) const COMMENTS_PATH: &str = "comments";

pub(crate) const POST_PREFIX: &str = formatcp!("{}/blogs", OPENAPI);
pub(crate) const BLOG_POST_PREFIX: &str = formatcp!("{}/blogposts", OPENAPI);
pub(crate) const BLOG_BACKEND_POST: &str = formatcp!("{}/potst", BLOG_BACKEND);
