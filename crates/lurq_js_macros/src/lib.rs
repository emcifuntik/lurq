//! The derives and attributes of `lurq_js` (design/js-bindings.md §4.5). Used through `lurq_js`, which re-exports
//! them: `#[derive(lurq_js::FromJs, lurq_js::IntoJs)]`, `#[lurq_js::class]` and `#[lurq_js::methods]`.

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as Tokens};
use quote::{format_ident, quote};
use syn::{
  Data, DeriveInput, Error, Fields, FnArg, ImplItem, ImplItemFn, ItemImpl, ItemStruct, Pat, ReturnType, Type,
  parse_macro_input, spanned::Spanned,
};

/// `snake_case` as JS writes it: `camelCase`.
fn camel(name: &str) -> String {
  let mut out = String::with_capacity(name.len());
  let mut upper = false;
  for (index, ch) in name.trim_start_matches("r#").chars().enumerate() {
    if ch == '_' && index > 0 {
      upper = true;
    } else if upper {
      out.extend(ch.to_uppercase());
      upper = false;
    } else {
      out.push(ch);
    }
  }
  out
}

/// A variant's name as a JS string: `NotStarted` is `"notStarted"`.
fn variant_name(name: &str) -> String {
  let mut chars = name.chars();
  chars
    .next()
    .map(|first| first.to_lowercase().chain(chars).collect())
    .unwrap_or_default()
}

fn is_option(ty: &Type) -> bool {
  matches!(ty, Type::Path(path) if path.path.segments.last().is_some_and(|segment| segment.ident == "Option"))
}

/// Takes a JS value as a Rust struct with named fields (an object, its keys in camelCase) or an enum of unit variants
/// (a string, the variant's name with its first letter in lower case).
#[proc_macro_derive(FromJs)]
pub fn derive_from_js(input: TokenStream) -> TokenStream {
  let input = parse_macro_input!(input as DeriveInput);
  from_js(&input).unwrap_or_else(Error::into_compile_error).into()
}

/// Gives a Rust struct with named fields or an enum of unit variants to JS, as `FromJs` takes them.
#[proc_macro_derive(IntoJs)]
pub fn derive_into_js(input: TokenStream) -> TokenStream {
  let input = parse_macro_input!(input as DeriveInput);
  into_js(&input).unwrap_or_else(Error::into_compile_error).into()
}

enum Shape<'a> {
  Struct(Vec<(&'a syn::Ident, &'a Type)>),
  Enum(Vec<&'a syn::Ident>),
}

fn shape(input: &DeriveInput) -> syn::Result<Shape<'_>> {
  if !input.generics.params.is_empty() {
    return Err(Error::new(
      input.generics.span(),
      "lurq_js's derives take a type without generics",
    ));
  }
  match &input.data {
    Data::Struct(data) => match &data.fields {
      Fields::Named(fields) => Ok(Shape::Struct(
        fields
          .named
          .iter()
          .map(|field| (field.ident.as_ref().expect("a named field"), &field.ty))
          .collect(),
      )),
      _ => Err(Error::new(
        input.ident.span(),
        "lurq_js's derives take a struct with named fields: JS sees it as an object",
      )),
    },
    Data::Enum(data) => data
      .variants
      .iter()
      .map(|variant| match variant.fields {
        Fields::Unit => Ok(&variant.ident),
        _ => Err(Error::new(
          variant.span(),
          "lurq_js's derives take an enum of unit variants: JS sees it as a string",
        )),
      })
      .collect::<syn::Result<_>>()
      .map(Shape::Enum),
    Data::Union(_) => Err(Error::new(input.ident.span(), "lurq_js's derives do not take a union")),
  }
}

/// The TypeScript declaration of the type, written once into `declarations`.
fn declaration(input: &DeriveInput, shape: &Shape<'_>, conversion: &Tokens) -> Tokens {
  let name = &input.ident;
  let name_text = name.to_string();
  match shape {
    Shape::Struct(fields) => {
      let lines = fields.iter().map(|(field, ty)| {
        let key = camel(&field.to_string());
        let optional = if is_option(ty) { "?" } else { "" };
        quote! {
          text.push_str(&::std::format!("  {}{}: {}\n", #key, #optional, <#ty as #conversion>::ts(declarations)));
        }
      });
      quote! {
        declarations.declare(#name_text, |declarations| {
          let mut text = ::std::format!("export interface {} {{\n", #name_text);
          #(#lines)*
          text.push('}');
          text
        })
      }
    }
    Shape::Enum(variants) => {
      let names: Vec<String> = variants
        .iter()
        .map(|variant| format!("{:?}", variant_name(&variant.to_string())))
        .collect();
      let union = names.join(" | ");
      quote! {
        declarations.declare(#name_text, |_| ::std::format!("export type {} = {}", #name_text, #union))
      }
    }
  }
}

fn from_js(input: &DeriveInput) -> syn::Result<Tokens> {
  let shape = shape(input)?;
  let name = &input.ident;
  let name_text = name.to_string();
  let conversion = quote!(::lurq_js::FromJs);
  let body = match &shape {
    Shape::Struct(fields) => {
      let fields = fields.iter().map(|(field, _)| {
        let key = camel(&field.to_string());
        quote! { #field: ::lurq_js::__private::field(&mut fields, #key)? }
      });
      quote! {
        let mut fields = ::lurq_js::__private::fields(value, #name_text)?;
        ::std::result::Result::Ok(Self { #(#fields),* })
      }
    }
    Shape::Enum(variants) => {
      let arms = variants.iter().map(|variant| {
        let text = variant_name(&variant.to_string());
        quote! { #text => ::std::result::Result::Ok(Self::#variant) }
      });
      let expected = variants
        .iter()
        .map(|variant| format!("{:?}", variant_name(&variant.to_string())))
        .collect::<Vec<_>>()
        .join(" or ");
      quote! {
        let text = ::lurq_js::__private::text(value, #expected)?;
        match text.as_ref() {
          #(#arms,)*
          other => ::std::result::Result::Err(::lurq_js::Mismatch::new(#expected, &::std::format!("{other:?}"))),
        }
      }
    }
  };
  let ts = declaration(input, &shape, &conversion);
  Ok(quote! {
    impl ::lurq_js::FromJs for #name {
      fn from_js(value: ::lurq_js::Prop) -> ::std::result::Result<Self, ::lurq_js::Mismatch> {
        #body
      }

      fn ts(declarations: &mut ::lurq_js::Declarations) -> ::std::string::String {
        #ts
      }
    }
  })
}

fn into_js(input: &DeriveInput) -> syn::Result<Tokens> {
  let shape = shape(input)?;
  let name = &input.ident;
  let conversion = quote!(::lurq_js::IntoJs);
  let body = match &shape {
    Shape::Struct(fields) => {
      let entries = fields.iter().map(|(field, _)| {
        let key = camel(&field.to_string());
        quote! { (::std::convert::From::from(#key), ::lurq_js::IntoJs::into_js(self.#field)?) }
      });
      quote! { ::std::result::Result::Ok(::lurq_js::Prop::Map(::std::vec![#(#entries),*])) }
    }
    Shape::Enum(variants) => {
      let arms = variants.iter().map(|variant| {
        let text = variant_name(&variant.to_string());
        quote! { Self::#variant => #text }
      });
      quote! {
        ::std::result::Result::Ok(::lurq_js::Prop::String(::std::convert::From::from(match self { #(#arms),* })))
      }
    }
  };
  let ts = declaration(input, &shape, &conversion);
  Ok(quote! {
    impl ::lurq_js::IntoJs for #name {
      fn into_js(self) -> ::std::result::Result<::lurq_js::Prop, ::std::string::String> {
        #body
      }

      fn ts(declarations: &mut ::lurq_js::Declarations) -> ::std::string::String {
        #ts
      }
    }
  })
}

/// Marks a struct as a class JS makes instances of with `new`: its `#[lurq_js::methods]` give it a `#[constructor]`.
/// The app registers it with `Runtime::class::<T>("Name")`.
#[proc_macro_attribute]
pub fn class(attribute: TokenStream, item: TokenStream) -> TokenStream {
  if !attribute.is_empty() {
    return Error::new(Span::call_site(), "#[lurq_js::class] takes nothing")
      .into_compile_error()
      .into();
  }
  let item = parse_macro_input!(item as ItemStruct);
  let name = &item.ident;
  let (generics, arguments, bounds) = item.generics.split_for_impl();
  quote! {
    #item
    impl #generics ::lurq_js::JsClass for #name #arguments #bounds {}

    /// A value Rust returns to JS becomes an instance of the class.
    impl #generics ::lurq_js::IntoJs for #name #arguments #bounds {
      fn into_js(self) -> ::std::result::Result<::lurq_js::Prop, ::std::string::String> {
        ::lurq_js::__private::new_instance(self)
      }

      fn ts(declarations: &mut ::lurq_js::Declarations) -> ::std::string::String {
        declarations.native::<Self>()
      }
    }
  }
  .into()
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
  Method,
  Getter,
  Setter,
  Static,
  Constructor,
}

enum Receiver {
  None,
  Shared,
  Exclusive,
}

/// The methods of a type JS reaches: an object the app gives (`Runtime::object`) or a class (`Runtime::class`).
///
/// - `fn f(&self, ..)` and `fn f(&mut self, ..)` are methods; `async fn` ones are given a clone of the value (the type
///   derives `Clone`, keeping what it shares in an `Arc`) and return a promise;
/// - `#[get]` and `#[set]` make properties; `#[static_method]` is the class's own function; `#[constructor]` is what
///   `new` calls, returning `Self` or `Result<Self, E>`;
/// - `#[on_tokio]` on an `async fn` runs its future on Tokio (feature `tokio` of `lurq_js`, `Runtime::tokio`);
/// - arguments are `FromJs`, or `&T` and `&mut T` of a type given to JS, borrowed for the call; results `IntoJs`, a
///   value of a `#[lurq_js::class]` type becoming an instance of the class; a `Result`'s `Err` is thrown with its
///   `Display` text.
///
/// Names are in camelCase in JS. Methods without one of these forms are left as they are, for Rust alone, with
/// `#[js(skip)]`.
#[proc_macro_attribute]
pub fn methods(attribute: TokenStream, item: TokenStream) -> TokenStream {
  if !attribute.is_empty() {
    return Error::new(Span::call_site(), "#[lurq_js::methods] takes nothing")
      .into_compile_error()
      .into();
  }
  let mut item = parse_macro_input!(item as ItemImpl);
  methods_impl(&mut item)
    .map(|generated| quote!(#item #generated))
    .unwrap_or_else(Error::into_compile_error)
    .into()
}

fn take_attribute(function: &mut ImplItemFn, name: &str) -> bool {
  let before = function.attrs.len();
  function.attrs.retain(|attribute| !attribute.path().is_ident(name));
  before != function.attrs.len()
}

fn skipped(function: &mut ImplItemFn) -> bool {
  let mut skip = false;
  function.attrs.retain(|attribute| {
    let is_skip =
      attribute.path().is_ident("js") && attribute.parse_args::<syn::Ident>().is_ok_and(|ident| ident == "skip");
    skip |= is_skip;
    !is_skip
  });
  skip
}

fn methods_impl(item: &mut ItemImpl) -> syn::Result<Tokens> {
  if !item.generics.params.is_empty() {
    return Err(Error::new(
      item.generics.span(),
      "#[lurq_js::methods] takes an impl without generics",
    ));
  }
  let self_type = item.self_ty.clone();
  let mut members = Vec::new();
  let mut ts_lines = Vec::new();
  let mut constructor = None;

  for impl_item in &mut item.items {
    let ImplItem::Fn(function) = impl_item else { continue };
    if skipped(function) {
      continue;
    }
    let mut kind = Kind::Method;
    for (attribute, marked) in [
      ("get", Kind::Getter),
      ("set", Kind::Setter),
      ("static_method", Kind::Static),
      ("constructor", Kind::Constructor),
    ] {
      if take_attribute(function, attribute) {
        kind = marked;
      }
    }
    let rust_name = function.sig.ident.clone();
    // A setter is named for its property: `set_label` sets `label`.
    let property = rust_name.to_string();
    let property = match kind {
      Kind::Setter => property.strip_prefix("set_").unwrap_or(&property).to_owned(),
      _ => property,
    };
    let js_name = camel(&property);
    let is_async = function.sig.asyncness.is_some();
    let on_tokio = take_attribute(function, "on_tokio");
    if on_tokio && !is_async {
      return Err(Error::new(function.sig.span(), "#[on_tokio] is for an async fn"));
    }
    let later = if on_tokio {
      quote!(::lurq_js::__private::later_on_tokio)
    } else {
      quote!(::lurq_js::__private::later)
    };

    let mut receiver = Receiver::None;
    let mut arguments = Vec::new();
    for input in &function.sig.inputs {
      match input {
        FnArg::Receiver(given) => {
          if given.reference.is_none() {
            return Err(Error::new(
              given.span(),
              "a method JS calls takes &self or &mut self: the value stays where JS keeps it",
            ));
          }
          receiver = if given.mutability.is_some() {
            Receiver::Exclusive
          } else {
            Receiver::Shared
          };
        }
        FnArg::Typed(typed) => {
          let Pat::Ident(pattern) = typed.pat.as_ref() else {
            return Err(Error::new(
              typed.pat.span(),
              "an argument JS gives is named by an identifier",
            ));
          };
          arguments.push((pattern.ident.clone(), (*typed.ty).clone()));
        }
      }
    }
    match (kind, &receiver) {
      (Kind::Static | Kind::Constructor, Receiver::None) => {}
      (Kind::Static | Kind::Constructor, _) => {
        return Err(Error::new(
          function.sig.span(),
          "a #[static_method] or #[constructor] takes no self",
        ));
      }
      (_, Receiver::None) => {
        return Err(Error::new(
          function.sig.span(),
          "a method JS calls takes &self or &mut self; a function of the type alone is a #[static_method]",
        ));
      }
      _ => {}
    }
    if is_async && matches!(kind, Kind::Getter | Kind::Setter | Kind::Constructor) {
      return Err(Error::new(
        function.sig.span(),
        "a property or a constructor is not async",
      ));
    }

    let names: Vec<_> = arguments.iter().map(|(name, _)| name.clone()).collect();
    // Each argument is taken from JS, then borrowed if it is an instance (`&T`, `&mut T`), then given.
    let takes = arguments.iter().map(|(name, ty)| {
      let label = camel(&name.to_string());
      quote! { let #name = ::lurq_js::__private::take::<#ty, _>(&mut arguments, #label)?; }
    });
    let guards = arguments.iter().map(|(name, ty)| {
      quote! { let mut #name = ::lurq_js::__private::guard::<#ty, _>(&#name)?; }
    });
    let items = arguments.iter().map(|(name, ty)| {
      quote! { let #name = ::lurq_js::__private::item::<#ty, _>(&mut #name); }
    });
    let reads = quote! { #(#takes)* #(#guards)* #(#items)* };
    let params = arguments
      .iter()
      .map(|(name, ty)| {
        let label = camel(&name.to_string());
        quote! { ::std::format!("{}: {}", #label, ::lurq_js::__private::arg_ts::<#ty, _>(declarations)) }
      })
      .collect::<Vec<_>>();
    let returns = match &function.sig.output {
      ReturnType::Default => quote!(::std::string::String::from("void")),
      ReturnType::Type(_, ty) => quote!(<#ty as ::lurq_js::IntoJs>::ts(declarations)),
    };
    let returns = if is_async {
      quote!(::std::format!("Promise<{}>", #returns))
    } else {
      returns
    };

    if kind == Kind::Constructor {
      if constructor.is_some() {
        return Err(Error::new(function.sig.span(), "a type has one #[constructor]"));
      }
      constructor = Some(quote! {
        fn constructor() -> ::std::option::Option<::lurq_js::__private::Constructor<Self>> {
          ::std::option::Option::Some(|arguments| {
            let mut arguments = arguments.into_iter();
            #reads
            ::lurq_js::__private::instance(Self::#rust_name(#(#names),*))
          })
        }
      });
      ts_lines.push(quote! {
        ::std::format!("constructor({})", <[::std::string::String]>::join(&[#(#params),*], ", "))
      });
      continue;
    }

    let call = match (&receiver, is_async) {
      (Receiver::None, false) => quote! { ::lurq_js::__private::reply(Self::#rust_name(#(#names),*)) },
      (Receiver::None, true) => quote! { #later(Self::#rust_name(#(#names),*)) },
      (Receiver::Shared, false) => quote! {
        let this = ::lurq_js::__private::borrow(this)?;
        ::lurq_js::__private::reply(this.#rust_name(#(#names),*))
      },
      (Receiver::Exclusive, false) => quote! {
        let mut this = ::lurq_js::__private::borrow_mut(this)?;
        ::lurq_js::__private::reply(this.#rust_name(#(#names),*))
      },
      (_, true) => quote! {
        let this: Self = ::lurq_js::__private::clone_for_async(this)?;
        #later(async move { this.#rust_name(#(#names),*).await })
      },
    };
    let this_binding = if matches!(receiver, Receiver::None) {
      quote!(let _ = this;)
    } else {
      quote!(let this = ::lurq_js::__private::this(this)?;)
    };
    let kind_tokens = match kind {
      Kind::Method => quote!(::lurq_js::__private::MemberKind::Method),
      Kind::Getter => quote!(::lurq_js::__private::MemberKind::Getter),
      Kind::Setter => quote!(::lurq_js::__private::MemberKind::Setter),
      Kind::Static => quote!(::lurq_js::__private::MemberKind::Static),
      Kind::Constructor => unreachable!(),
    };
    members.push(quote! {
      ::lurq_js::__private::Member {
        name: #js_name,
        kind: #kind_tokens,
        call: |this, arguments| {
          #this_binding
          let mut arguments = arguments.into_iter();
          #reads
          #call
        },
      }
    });
    let line = match kind {
      Kind::Method => {
        quote! { ::std::format!("{}({}): {}", #js_name, <[::std::string::String]>::join(&[#(#params),*], ", "), #returns) }
      }
      Kind::Static => {
        quote! { ::std::format!("static {}({}): {}", #js_name, <[::std::string::String]>::join(&[#(#params),*], ", "), #returns) }
      }
      Kind::Getter => quote! { ::std::format!("get {}(): {}", #js_name, #returns) },
      Kind::Setter => {
        quote! { ::std::format!("set {}({})", #js_name, <[::std::string::String]>::join(&[#(#params),*], ", ")) }
      }
      Kind::Constructor => unreachable!(),
    };
    ts_lines.push(line);
  }

  let constructor = constructor.unwrap_or_default();
  let methods_trait = format_ident!("JsMethods");
  Ok(quote! {
    impl ::lurq_js::#methods_trait for #self_type {
      fn members() -> ::std::vec::Vec<::lurq_js::__private::Member<Self>> {
        ::std::vec![#(#members),*]
      }

      #constructor

      fn ts_members(declarations: &mut ::lurq_js::Declarations) -> ::std::vec::Vec<::std::string::String> {
        ::std::vec![#(#ts_lines),*]
      }
    }
  })
}
