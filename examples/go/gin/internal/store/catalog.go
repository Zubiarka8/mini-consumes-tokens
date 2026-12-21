package store

import (
	"strings"

	"ginstorefront/internal/models"
)

const PageSize = 6

type Filter struct {
	Q, Category, Sort string
	InStock           bool
	Page              int
}

const productSelect = `SELECT p.id, c.name, p.name, p.slug, p.description, p.short_description, p.price_cents, p.stock, p.members_only
	FROM products p JOIN categories c ON c.id = p.category_id `

type scanner interface{ Scan(dest ...any) error }

func scanProduct(r scanner) (*models.Product, error) {
	var p models.Product
	err := r.Scan(&p.ID, &p.Category, &p.Name, &p.Slug, &p.Description, &p.ShortDescription, &p.Price, &p.Stock, &p.MembersOnly)
	return &p, err
}

func loadImages(q Querier, p *models.Product) error {
	rows, err := q.Query("SELECT path, alt_text FROM product_images WHERE product_id = ? ORDER BY position", p.ID)
	if err != nil {
		return internal(err)
	}
	defer rows.Close()
	for rows.Next() {
		var im models.Image
		if err := rows.Scan(&im.Path, &im.Alt); err != nil {
			return internal(err)
		}
		p.Images = append(p.Images, im)
	}
	return internal(rows.Err())
}

// Search returns one page of products and the page count.
func Search(q Querier, f Filter) ([]*models.Product, int, error) {
	where, args := []string{"1 = 1"}, []any{}
	if t := strings.TrimSpace(f.Q); t != "" {
		like := "%" + strings.NewReplacer("%", `\%`, "_", `\_`).Replace(t) + "%"
		where = append(where, `(p.name LIKE ? ESCAPE '\' OR p.description LIKE ? ESCAPE '\')`)
		args = append(args, like, like)
	}
	if f.Category != "" {
		where = append(where, "c.slug = ?")
		args = append(args, f.Category)
	}
	if f.InStock {
		where = append(where, "p.stock > 0")
	}
	order := map[string]string{"price_asc": "p.price_cents, p.id", "price_desc": "p.price_cents DESC, p.id"}[f.Sort]
	if order == "" {
		order = "p.name"
	}
	cond := strings.Join(where, " AND ")
	var total int
	if err := q.QueryRow("SELECT COUNT(*) FROM products p JOIN categories c ON c.id = p.category_id WHERE "+cond, args...).Scan(&total); err != nil {
		return nil, 0, internal(err)
	}
	pages := (total + PageSize - 1) / PageSize
	page := max(1, min(f.Page, max(pages, 1)))
	rows, err := q.Query(productSelect+"WHERE "+cond+" ORDER BY "+order+" LIMIT ? OFFSET ?", append(args, PageSize, (page-1)*PageSize)...)
	if err != nil {
		return nil, 0, internal(err)
	}
	var out []*models.Product
	for rows.Next() {
		p, err := scanProduct(rows)
		if err != nil {
			rows.Close()
			return nil, 0, internal(err)
		}
		out = append(out, p)
	}
	rows.Close()
	for _, p := range out {
		if err := loadImages(q, p); err != nil {
			return nil, 0, err
		}
	}
	return out, pages, nil
}

func ProductBySlug(q Querier, slug string) (*models.Product, error) {
	p, err := scanProduct(q.QueryRow(productSelect+"WHERE p.slug = ?", slug))
	if isNoRows(err) {
		return nil, nil
	}
	if err != nil {
		return nil, internal(err)
	}
	return p, loadImages(q, p)
}

func ProductByID(q Querier, id int64) (*models.Product, error) {
	p, err := scanProduct(q.QueryRow(productSelect+"WHERE p.id = ?", id))
	if isNoRows(err) {
		return nil, nil
	}
	if err != nil {
		return nil, internal(err)
	}
	return p, loadImages(q, p)
}

// AllProducts lists every product by id for the admin pages.
func AllProducts(q Querier) ([]*models.Product, error) {
	rows, err := q.Query(productSelect + "ORDER BY p.id")
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	var out []*models.Product
	for rows.Next() {
		p, err := scanProduct(rows)
		if err != nil {
			return nil, internal(err)
		}
		out = append(out, p)
	}
	return out, internal(rows.Err())
}

func Categories(q Querier) ([][2]string, error) {
	rows, err := q.Query("SELECT slug, name FROM categories ORDER BY id")
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	var out [][2]string
	for rows.Next() {
		var c [2]string
		if err := rows.Scan(&c[0], &c[1]); err != nil {
			return nil, internal(err)
		}
		out = append(out, c)
	}
	return out, internal(rows.Err())
}

func FavoriteIDs(q Querier, userID int64) (map[int64]bool, error) {
	rows, err := q.Query("SELECT product_id FROM favorites WHERE user_id = ?", userID)
	if err != nil {
		return nil, internal(err)
	}
	defer rows.Close()
	out := map[int64]bool{}
	for rows.Next() {
		var id int64
		if err := rows.Scan(&id); err != nil {
			return nil, internal(err)
		}
		out[id] = true
	}
	return out, internal(rows.Err())
}

func SetFavorite(q Querier, userID, productID int64, on bool) error {
	if p, err := ProductByID(q, productID); err != nil || p == nil {
		return Reject("That product does not exist.")
	}
	query := "INSERT OR IGNORE INTO favorites (user_id, product_id) VALUES (?, ?)"
	if !on {
		query = "DELETE FROM favorites WHERE user_id = ? AND product_id = ?"
	}
	_, err := q.Exec(query, userID, productID)
	return internal(err)
}

func Favorites(q Querier, userID int64) ([]*models.Product, error) {
	rows, err := q.Query(productSelect+"JOIN favorites f ON f.product_id = p.id WHERE f.user_id = ? ORDER BY p.name", userID)
	if err != nil {
		return nil, internal(err)
	}
	var out []*models.Product
	for rows.Next() {
		p, err := scanProduct(rows)
		if err != nil {
			rows.Close()
			return nil, internal(err)
		}
		out = append(out, p)
	}
	rows.Close()
	for _, p := range out {
		if err := loadImages(q, p); err != nil {
			return nil, err
		}
	}
	return out, nil
}
