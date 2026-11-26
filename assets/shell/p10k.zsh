# Portable Kiterm preset: lean two-line prompt with Kanagawa-inspired colors.
# No usernames, private paths, aliases or machine-specific plugins.
# Edit this file or run `p10k configure` to customize it.
() {
  emulate -L zsh
  typeset -g POWERLEVEL9K_MODE=nerdfont-complete
  typeset -ga POWERLEVEL9K_LEFT_PROMPT_ELEMENTS=(os_icon dir vcs newline prompt_char)
  typeset -ga POWERLEVEL9K_RIGHT_PROMPT_ELEMENTS=(status command_execution_time background_jobs virtualenv nvm rust_version)
  typeset -g POWERLEVEL9K_BACKGROUND='#1f1f28'
  typeset -g POWERLEVEL9K_FOREGROUND='#dcd7ba'
  typeset -g POWERLEVEL9K_LEFT_SEGMENT_SEPARATOR=''
  typeset -g POWERLEVEL9K_RIGHT_SEGMENT_SEPARATOR=''
  typeset -g POWERLEVEL9K_LEFT_SUBSEGMENT_SEPARATOR=' '
  typeset -g POWERLEVEL9K_RIGHT_SUBSEGMENT_SEPARATOR=' '
  typeset -g POWERLEVEL9K_MULTILINE_FIRST_PROMPT_PREFIX='%238F╭─'
  typeset -g POWERLEVEL9K_MULTILINE_NEWLINE_PROMPT_PREFIX='%238F├─'
  typeset -g POWERLEVEL9K_MULTILINE_LAST_PROMPT_PREFIX='%238F╰─'
  typeset -g POWERLEVEL9K_PROMPT_ADD_NEWLINE=true
  typeset -g POWERLEVEL9K_DIR_FOREGROUND='#7e9cd8'
  typeset -g POWERLEVEL9K_DIR_ANCHOR_FOREGROUND='#6a9589'
  typeset -g POWERLEVEL9K_SHORTEN_STRATEGY=truncate_to_unique
  typeset -g POWERLEVEL9K_DIR_ANCHOR_BOLD=true
  typeset -g POWERLEVEL9K_VCS_CLEAN_FOREGROUND='#76946a'
  typeset -g POWERLEVEL9K_VCS_MODIFIED_FOREGROUND='#c0a36e'
  typeset -g POWERLEVEL9K_VCS_CONFLICTED_FOREGROUND='#c34043'
  typeset -g POWERLEVEL9K_PROMPT_CHAR_OK_VIINS_FOREGROUND=76
  typeset -g POWERLEVEL9K_PROMPT_CHAR_ERROR_VIINS_FOREGROUND=196
  typeset -g POWERLEVEL9K_STATUS_OK=false
  typeset -g POWERLEVEL9K_COMMAND_EXECUTION_TIME_THRESHOLD=3
  typeset -g POWERLEVEL9K_COMMAND_EXECUTION_TIME_FOREGROUND='#957fb8'
  typeset -g POWERLEVEL9K_TRANSIENT_PROMPT=always
  typeset -g POWERLEVEL9K_INSTANT_PROMPT=quiet
  typeset -g POWERLEVEL9K_CONFIG_FILE=${KITERM_CONFIG_DIR}/p10k.zsh
  (( ! ${+functions[p10k]} )) || p10k reload
}
