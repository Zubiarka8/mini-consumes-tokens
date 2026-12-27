from django.urls import path

from .views import (
    cancel_membership,
    join_plan,
    plan_list,
)

app_name = "promotions"
urlpatterns = [
    path("", plan_list, name="plans"),
    path("<slug:code>/join/", join_plan, name="join"),
    path("cancel/", cancel_membership, name="cancel"),
]
