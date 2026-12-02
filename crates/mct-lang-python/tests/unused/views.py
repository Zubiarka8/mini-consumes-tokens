from django.http import HttpResponse
from django.urls import path


def book_list(request):
    return HttpResponse("books")


def orphan_view(request):
    return HttpResponse("never routed")


urlpatterns = [path("books/", book_list)]
