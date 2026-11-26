ZDOTDIR=$_kiterm_user_zdotdir
[[ ! -r $ZDOTDIR/.zshrc ]] || source "$ZDOTDIR/.zshrc"
[[ ! -r $KITERM_CONFIG_DIR/zshrc ]] || source "$KITERM_CONFIG_DIR/zshrc"
_kiterm_user_zdotdir=${ZDOTDIR:-$HOME}
ZDOTDIR=$_kiterm_zdotdir
