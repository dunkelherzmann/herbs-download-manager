//! Sign-ins' words (§ Sign-ins, layout.md "Settings and Sign-ins"), as the Mac app (SignIns.swift) has them.

pub const TITLE: &str = "Sign-ins";
pub const ADD: &str = "Add…";
pub const ADD_HOVER: &str = "Add a site's user name, password, cookies or referer";
pub const EDIT: &str = "Edit…";
pub const EDIT_HOVER: &str = "Change the selected sign-in";
pub const DELETE: &str = "Delete";
pub const DELETE_HOVER: &str = "Delete the selected sign-in from the app";
pub const LOCK: &str = "Lock";
pub const UNLOCK: &str = "Unlock…";
pub const LOCK_HOVER: &str = "Lock saved sign-ins; the Administrator Password is asked for again";
pub const UNLOCK_HOVER: &str = "Unlock saved sign-ins with the Administrator Password";
pub const CHANGE_PASSWORD: &str = "Change Administrator Password…";
pub const CREATE_PASSWORD: &str = "Create Administrator Password…";
pub const PASSWORD_HOVER: &str = "Change or remove the Administrator Password that encrypts saved sign-ins";
pub const CREATE_HOVER: &str = "Create an Administrator Password to encrypt saved sign-ins";
pub const DIMMED: &str = "{hover}\n{why}";
pub const NONE_SELECTED: &str = "Select a sign-in first";
pub const LOCKED_WHY: &str = "Saved sign-ins are locked: unlock them first";
pub const NO_PASSWORD_WHY: &str = "There is no Administrator Password to lock them with";

pub const LIST: &str = "Saved sign-ins";
pub const SITE: &str = "Site";
pub const USER: &str = "User name";
pub const PASSWORD: &str = "Password";
pub const EXTRA: &str = "Cookies and referer";
pub const STORED: &str = "Stored";
pub const SORT_HOVER: &str = "Sort by site, A to Z or Z to A";
pub const HIDDEN: &str = "••••••";
pub const LOCKED: &str = "Locked";
pub const COOKIES: &str = "cookies";
pub const REFERER: &str = "referer";
pub const ENCRYPTED: &str = "Encrypted";
pub const PLAIN: &str = "Plain text";
pub const ROW_HOVER: &str = "Double-click to edit";

pub const STATUS_NOT_CHOSEN: &str = "Sign-ins are asked for when a download needs one. Create an Administrator Password to encrypt the ones you save.";
pub const STATUS_PLAIN: &str = "Saved sign-ins are stored as plain text. Create an Administrator Password to encrypt them.";
pub const STATUS_LOCKED: &str = "Saved sign-ins are encrypted and locked. Unlock them to see or change passwords.";
pub const STATUS_UNLOCKED: &str = "Unlocked until the app quits. Passwords and cookies are encrypted with the Administrator Password; sites and user names stay readable.";

pub const ADD_HEADING: &str = "Add a Sign-in";
pub const EDIT_HEADING: &str = "Edit the Sign-in for {site}";
pub const FORM_BODY: &str = "Downloads from the site and its subdomains send these. Leave out what the site doesn't need.";
pub const FIELD_SITE: &str = "Site, such as example.com";
pub const FIELD_SITE_HOVER: &str = "The site these apply to; its subdomains too";
pub const FIELD_USER: &str = "User name";
pub const FIELD_USER_HOVER: &str = "The user name for this site";
pub const FIELD_PASSWORD: &str = "Password";
pub const FIELD_PASSWORD_HOVER: &str = "The password for this site";
pub const FIELD_COOKIES: &str = "Cookies, such as session=abc123";
pub const FIELD_COOKIES_HOVER: &str = "The Cookie header downloads from this site send, as name=value pairs separated by semicolons";
pub const FIELD_REFERER: &str = "Referer, the page links come from";
pub const FIELD_REFERER_HOVER: &str = "For sites that only allow downloads coming from one of their pages";
/// The short labels left of the form's fields.
pub const LABEL_SITE: &str = "Site:";
pub const LABEL_USER: &str = "User name:";
pub const LABEL_PASSWORD: &str = "Password:";
pub const LABEL_COOKIES: &str = "Cookies:";
pub const LABEL_REFERER: &str = "Referer:";
pub const SAVE: &str = "Save";
pub const CANCEL: &str = "Cancel";
pub const OK: &str = "OK";

pub const DELETE_HEADING: &str = "Delete the sign-in for {site}?";
pub const DELETE_BODY: &str = "Its user name, password, cookies and referer are removed from the app. This can't be undone.";

pub const SETUP_HEADING: &str = "Create an Administrator Password";
pub const SETUP_BODY: &str = "Herb's Download Manager keeps saved sign-ins inside the app. To encrypt them, create an Administrator Password; you'll enter it once each time you open the app, when a download first needs a saved sign-in.\n\nWithout one, saved sign-ins (passwords and cookies included) are stored as plain text, which is a security risk: anyone or anything that can read your files could read them.";
pub const NOT_NOW: &str = "Not Now";
pub const STORE_PLAIN: &str = "Store as Plain Text";
pub const PLAIN_HEADING: &str = "Store saved sign-ins as plain text?";
pub const PLAIN_BODY: &str = "Passwords and cookies you save will be readable by anyone or anything that can read your files. You can create an Administrator Password later in Settings ▸ Sign-ins.";

pub const CHANGE_HEADING: &str = "Change Administrator Password";
pub const CREATE_HEADING: &str = "Create Administrator Password";
pub const CHANGE_BODY: &str = "Saved sign-ins are encrypted again with the new password.\n\nLeave both new password fields blank to remove the Administrator Password: saved sign-ins are then stored as plain text, unprotected.";
pub const CREATE_BODY: &str = "Saved sign-ins will be encrypted with this password. It can't be recovered if you forget it; you would have to delete your sign-ins and enter them again.";
pub const CURRENT: &str = "Current password";
pub const CURRENT_HOVER: &str = "The Administrator Password you use now";
pub const NEW_BLANK: &str = "New password (blank to remove)";
pub const NEW_LONG: &str = "New password (at least 8 characters)";
pub const NEW_HOVER: &str = "The new Administrator Password";
pub const CONFIRM: &str = "Confirm new password";
pub const CONFIRM_HOVER: &str = "The new Administrator Password again";
pub const CHANGE_BUTTON: &str = "Change Password";
pub const CREATE_BUTTON: &str = "Create Password";
pub const NO_MATCH: &str = "The new passwords don't match.";
pub const WRONG_CURRENT: &str = "The current password is wrong.";
pub const REMOVE_HEADING: &str = "Remove the Administrator Password?";
pub const REMOVE_BODY: &str = "Saved sign-ins, passwords and cookies included, will be stored as plain text: anyone or anything that can read your files could read them.";
pub const REMOVE_BUTTON: &str = "Remove Password";

pub const UNLOCK_HEADING: &str = "Unlock Saved Sign-ins";
pub const UNLOCK_BODY: &str = "Enter the Administrator Password to use your saved sign-ins.";
pub const UNLOCK_BUTTON: &str = "Unlock";
pub const ADMIN_FIELD: &str = "Administrator Password";
pub const ADMIN_FIELD_HOVER: &str = "The Administrator Password that encrypts saved sign-ins";
pub const NOT_THE_PASSWORD: &str = "That isn't the Administrator Password.";
