library(stats)

DEFAULT_WINDOW <- 7

fit_trend <- function(values) {
  smooth(values)
}

Series <- setRefClass("Series",
  fields = list(points = "numeric"),
  methods = list(mean_value = function() { mean(points) })
)

report_trend <- function(x) {
  fit_trend(x)
}
