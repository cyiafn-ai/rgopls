// Package gen has a type parameter.
package gen

// Same gives back what it gets.
func Same[T any](x T) T { return x }
