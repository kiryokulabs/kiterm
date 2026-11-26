ZDOTDIR=$_kiterm_user_zdotdir
[[ ! -r $ZDOTDIR/.zprofile ]] || source "$ZDOTDIR/.zprofile"
_kiterm_user_zdotdir=${ZDOTDIR:-$HOME}
ZDOTDIR=$_kiterm_zdotdir
