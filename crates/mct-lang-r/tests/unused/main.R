source("util.R")

run <- function() {
  account <- Account$new()
  used_helper(3)
  lapply(X = 1:2, mapped_by_position)
  sapply(FUN = mapped_by_name, 1:2)
  mapped_by_pipe |> lapply(X = 1:2, FUN = _)
  piped_as_data |> lapply(X = _, FUN = mapped_by_name)
}

run()
