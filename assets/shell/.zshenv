# Forward personal startup files; never replace the user's shell configuration.
typeset -g _kiterm_zdotdir=$ZDOTDIR
ZDOTDIR=${KITERM_USER_ZDOTDIR:-$HOME}
[[ ! -r $ZDOTDIR/.zshenv ]] || source "$ZDOTDIR/.zshenv"
typeset -g _kiterm_user_zdotdir=${ZDOTDIR:-$HOME}
ZDOTDIR=$_kiterm_zdotdir
