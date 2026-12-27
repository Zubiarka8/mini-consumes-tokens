from django.urls import path


def home(request):
    return request


def routes():
    return [path("", home)]
