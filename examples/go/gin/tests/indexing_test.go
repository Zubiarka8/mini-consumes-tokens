// Indexes a disposable copy of this example with mct-cli and checks exact rows.
//
// Set MCT_CLI to a compatible binary (0.4.0 or later with Go and the `call` command); without it the
// test looks for mct-cli on PATH. The project is copied to a temporary directory first, so no index
// is ever written into the checkout. Unsupported cases are asserted as they behave today: a product
// fix makes them fail and prompts moving them into the supported rows.
package tests

import (
	"io"
	"io/fs"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
)

// A global, a parameter and a local with one name, and a use of the global. Production Go has no
// such pair, so the temporary copy gets this fixture; it is never written to the checkout.
const scopeFixture = `package store

const scopeLimit = 5

func paramShadows(scopeLimit int) int { return scopeLimit + 1 }

func localShadows() int {
	scopeLimit := 2
	return scopeLimit * 2
}

func globalUsed() int { return scopeLimit }
`

func cli(t *testing.T) string {
	t.Helper()
	if path := os.Getenv("MCT_CLI"); path != "" {
		return path
	}
	path, err := exec.LookPath("mct-cli")
	if err != nil {
		t.Fatal("mct-cli not found: set MCT_CLI to a compatible binary")
	}
	return path
}

// copyProject copies the project without databases, mail, indexes or photos (the photos carry no symbols).
func copyProject(t *testing.T, from, to string) {
	t.Helper()
	err := filepath.WalkDir(from, func(path string, d fs.DirEntry, err error) error {
		if err != nil {
			return err
		}
		rel, _ := filepath.Rel(from, path)
		skip := d.Name() == "data" || d.Name() == ".mct-index" || strings.HasSuffix(d.Name(), ".jpg") || strings.Contains(d.Name(), ".db")
		if skip {
			if d.IsDir() {
				return filepath.SkipDir
			}
			return nil
		}
		if d.IsDir() {
			return os.MkdirAll(filepath.Join(to, rel), 0o755)
		}
		in, err := os.Open(path)
		if err != nil {
			return err
		}
		defer in.Close()
		out, err := os.Create(filepath.Join(to, rel))
		if err != nil {
			return err
		}
		defer out.Close()
		_, err = io.Copy(out, in)
		return err
	})
	if err != nil {
		t.Fatal(err)
	}
}

func TestTheIsolatedIndexReturnsTheExpectedRows(t *testing.T) {
	root := t.TempDir()
	project := filepath.Join(root, "gin")
	copyProject(t, "..", project)
	if err := os.WriteFile(filepath.Join(project, "internal/store/scope_fixture.go"), []byte(scopeFixture), 0o644); err != nil {
		t.Fatal(err)
	}
	run := func(args ...string) string {
		out, err := exec.Command(cli(t), append([]string{"--root", project}, args...)...).CombinedOutput()
		if err != nil {
			t.Fatalf("mct-cli %v failed: %v\n%s", args, err, out)
		}
		return string(out)
	}
	init := run("init")
	call := func(tool, args string) string { return run("call", "--tool", tool, "--args", args) }
	expect := func(what, output string, rows ...string) {
		t.Helper()
		for _, row := range rows {
			if !strings.Contains(output, row) {
				t.Errorf("%s: no row %q in\n%s", what, row, output)
			}
		}
	}

	expect("function definition with location, signature and return type", call("find_symbol", `{"name":"Adjust"}`),
		`internal/store/inventory.go,6,1,go,function,Adjust,store,,"func Adjust(q Querier, productID, delta int64, reason, reference string) error"`)
	expect("method with its receiver type", call("find_symbol", `{"name":"Tx"}`),
		`internal/store/db.go,99,1,go,method,Tx,DB,,func (d *DB) Tx(fn func(tx *sql.Tx) error) error`)
	expect("handler method on the App type", call("find_symbol", `{"name":"catalog"}`),
		`internal/web/shop.go,50,1,go,method,catalog,App,,func (a *App) catalog(c *gin.Context)`)

	// The same name in different scopes: a package constant, a parameter and a local.
	expect("global and shadowing parameter and local", call("find_symbol", `{"name":"scopeLimit"}`),
		`internal/store/scope_fixture.go,3,7,go,constant,scopeLimit,store,,const scopeLimit`,
		`internal/store/scope_fixture.go,5,19,go,variable,scopeLimit,paramShadows,,`,
		`internal/store/scope_fixture.go,8,2,go,variable,scopeLimit,localShadows,,`)
	// Limit as it behaves today: a parameter and a local are both kind variable, and a use of the
	// global is not a reference row. The intended result is one reference from globalUsed.
	expect("use of the global is not a reference row", call("find_references", `{"symbol":"scopeLimit"}`),
		"No reference(s) found for `scopeLimit`.")

	// Calls resolved across files, and the receiver of an interface method.
	callers := call("find_callers", `{"function":"Adjust"}`)
	expect("callers across files", callers,
		"5 caller(s) of this function:",
		"internal/store/checkout.go,43,13,go,PlaceOrder,calls,Adjust,1,resolved,declared,1,internal/store/inventory.go:6 in store",
		"internal/store/inventory.go,26,9,go,Restock,calls,Adjust,1,resolved,declared,1,L6 in store",
		"internal/store/orders.go,119,13,go,CancelOrder,calls,Adjust,1,resolved,declared,1,internal/store/inventory.go:6 in store",
		"internal/store/returns.go,125,13,go,DecideReturn,calls,Adjust,1,resolved,declared,1,internal/store/inventory.go:6 in store",
		"internal/store/seed.go,136,15,go,seedCatalogRows,calls,Adjust,1,resolved,declared,1,internal/store/inventory.go:6 in store")
	expect("calls inside one file, an interface method and an external call", call("find_calls", `{"function":"CancelOrder"}`),
		"8 call(s) made by this function:",
		"internal/store/orders.go,108,12,go,CancelOrder,calls,FindOrder,1,resolved,declared,1,L25 in store",
		"internal/store/orders.go,123,17,go,CancelOrder,calls,Exec,1,resolved,declared,1,internal/store/db.go:23 in Querier",
		"internal/store/orders.go,119,68,go,CancelOrder,calls,Sprintf,1,external,,0,",
		"internal/store/orders.go,126,9,go,CancelOrder,calls,recordEvent,1,resolved,declared,1,L19 in store")
	expect("method call resolved through its receiver", call("find_references", `{"symbol":"IsMember"}`),
		"internal/store/cart.go,24,28,go,AddToCart,calls,IsMember,1,resolved,declared,1,internal/models/models.go:50 in User")

	// Types used across packages, and the re-export module.
	expect("type references across packages", call("find_references", `{"symbol":"StoreError"}`),
		"internal/web/helpers.go,14,10,go,fieldOf,references,StoreError,1,resolved,declared,1,internal/store/db.go:29 in store",
		"internal/web/server.go,215,10,go,fail,references,StoreError,1,resolved,declared,1,internal/store/db.go:29 in store")

	// Skeleton: bodies collapsed.
	expect("skeleton", call("get_file_skeleton", `{"path":"internal/store/inventory.go"}`),
		"Skeleton of `internal/store/inventory.go` (3 top-level symbol(s), bodies collapsed):",
		"func Adjust(q Querier, productID, delta int64, reason, reference string) error {\n    // ...\n}")

	// Limits as they behave today. Module-local imports have no edge to a file; only the standard
	// library and external packages are listed. Intended: edges to internal/store and internal/models.
	graph := call("get_dependency_graph", `{"module":"internal/web/server.go"}`)
	expect("module imports are external only", graph, "edges[0]{from,to,depth}:", "github.com/gin-gonic/gin", "html/template")
	// Go templates: 13 of 18 parse as plain HTML with a module row and a few element rows; the five that
	// fail (init issue lines) have no rows. Template actions and {{template}} links are not edges.
	expect("five templates fail the HTML parser", init, "5 issue(s):",
		"internal/web/templates/admin-promotions.html [SyntaxError]: line 12: syntax error",
		"internal/web/templates/catalog.html [SyntaxError]: line 10: syntax error",
		"internal/web/templates/parts.html [SyntaxError]: line 11: syntax error",
		"internal/web/templates/checkout.html [SyntaxError]: line 15: syntax error",
		"internal/web/templates/cart.html [SyntaxError]: line 13: syntax error")
	expect("a parsed template has module and element rows", call("list_symbols", `{"path":"internal/web/templates/order.html"}`),
		"3 symbol(s) under `internal/web/templates/order.html`:", "module,order,1,23,", "element,{{$name}},18,18,", "element,{{$name}}-error,19,19,")
	expect("the layout is parsed", call("list_symbols", `{"path":"internal/web/templates/layout.html"}`),
		"module,layout,1,46,", "element,nav,17,37,")
	expect("a failed template has no rows", call("list_symbols", `{"path":"internal/web/templates/catalog.html"}`), "No symbols found under `internal/web/templates/catalog.html`.")
	expect("a template name is not a reference target", call("find_references", `{"symbol":"order.html"}`), "No reference(s) found for `order.html`.")
	expect("a defined template name is not a reference target", call("find_references", `{"symbol":"card"}`), "No reference(s) found for `card`.")

	// Gin routes and middleware: registrations are ordinary calls on the engine or a group, unresolved
	// because the receiver type comes from another module. Handlers and middleware passed as method
	// values (a.cartAdd, a.csrf) are not references, so they look unused. Intended: a route entry and
	// a reference from New to each handler.
	expect("route registration calls", call("find_calls", `{"function":"New"}`), "57 call(s) made by this function",
		"internal/web/server.go,54,4,go,New,calls,Use,1,unresolved,,0,",
		"internal/web/server.go,56,5,go,New,calls,Static,1,unresolved,,0,",
		"internal/web/server.go,58,4,go,New,calls,NoRoute,1,unresolved,,0,",
		"internal/web/server.go,58,37,go,New,calls,errorPage,1,resolved,declared,1,L206 in App",
		"internal/web/server.go,60,4,go,New,calls,GET,1,unresolved,,0,")
	expect("handler passed as a method value has no references", call("find_references", `{"symbol":"cartAdd"}`), "No reference(s) found for `cartAdd`.")
	expect("handler has no callers", call("find_callers", `{"function":"cartAdd"}`), "No caller(s) of this function found for `cartAdd`.")
	expect("middleware passed as a method value has no references", call("find_references", `{"symbol":"csrf"}`), "No reference(s) found for `csrf`.")

	// Type aliases: the re-export module declares them; the struct they point to is a separate row.
	expect("alias and target", call("find_symbol", `{"name":"User"}`), "2 definition(s) of `User`:",
		"internal/models/models.go,44,6,go,struct,User,models,,type User struct",
		"internal/store/exports.go,8,2,go,type_alias,User,store,,type User = models.User")
	expect("alias skeleton", call("get_file_skeleton", `{"path":"internal/store/exports.go"}`), "(8 top-level symbol(s), bodies collapsed)", "Money         = models.Money", "ReturnRequest = models.ReturnRequest")

	// Test discovery: Go test functions are found by path; helpers in a _test.go file are listed too, and a
	// symbol reaches its tests through the call graph (two hops here).
	expect("tests by path include helpers", call("find_tests", `{"path":"internal"}`), "Tests under `internal`:",
		"internal/store/store_test.go,53,go,TestSeedIsRepeatableAndRefusesWeakPasswords,function,path",
		"internal/store/store_test.go,14,go,seeded,function,path")
	expect("tests reaching a symbol", call("find_tests", `{"symbol":"Adjust"}`), "Tests reaching `Adjust` within 2 hop(s): 1",
		"internal/store/store_test.go,204,50,go,TestReturnsRefundProRataMinusFeeAndRestock,path,likely,2")
}
