// Command ginstorefront serves the Gin storefront; --seed loads the deterministic demo data first.
package main

import (
	"flag"
	"fmt"
	"log"
	"os"
	"path/filepath"

	"ginstorefront/internal/store"
	"ginstorefront/internal/web"
)

func main() {
	seed := flag.Bool("seed", false, "load the demo data (STORE_SEED_PASSWORD sets the demo password)")
	dataDir := flag.String("data-dir", "data", "directory for the database and the confirmation mail")
	flag.Parse()
	if err := os.MkdirAll(*dataDir, 0o755); err != nil {
		log.Fatal(err)
	}
	db, err := store.Open(filepath.Join(*dataDir, "store.db"), filepath.Join(*dataDir, "mail"))
	if err != nil {
		log.Fatal(err)
	}
	if *seed {
		password, err := db.Seed(os.Getenv("STORE_SEED_PASSWORD"))
		if err != nil {
			log.Fatal(err)
		}
		fmt.Println("Seeded. Demo password for the four users:", password)
	}
	ok, bad := db.RecoverConfirmations()
	fmt.Printf("Pending confirmations: %d delivered, %d still failing.\n", ok, bad)
	router, err := web.New(db, "static")
	if err != nil {
		log.Fatal(err)
	}
	port := os.Getenv("PORT")
	if port == "" {
		port = "8080"
	}
	log.Fatal(router.Run("127.0.0.1:" + port))
}
