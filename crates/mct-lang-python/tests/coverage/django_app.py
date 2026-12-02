from django.db import models
from django.http import HttpResponse
from django.urls import path
from django.views import View


class Book(models.Model):
    title = models.CharField(max_length=200)
    published = models.DateField()

    class Meta:
        ordering = ["title"]

    def __str__(self) -> str:
        return self.title


class BookView(View):
    def get(self, request, pk: int) -> HttpResponse:
        book = Book.objects.get(pk=pk)
        return HttpResponse(str(book))


def book_list(request):
    return HttpResponse(", ".join(b.title for b in Book.objects.all()))


urlpatterns = [
    path("books/", book_list),
    path("books/<int:pk>/", BookView.as_view()),
]
