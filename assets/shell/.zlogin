ZDOTDIR=$_kiterm_user_zdotdir
[[ ! -r $ZDOTDIR/.zlogin ]] || source "$ZDOTDIR/.zlogin"
# Normal/nested Zsh and logout must use the user's original directory.
unset _kiterm_zdotdir _kiterm_user_zdotdir KITERM_USER_ZDOTDIR
