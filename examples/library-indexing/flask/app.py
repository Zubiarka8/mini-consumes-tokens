from flask import Flask
from store.views import products

def create_app():
    app = Flask(__name__)
    app.register_blueprint(products)
    return app
