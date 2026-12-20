// Copyright 2026 olivetty (https://github.com/olivetty)
// SPDX-License-Identifier: MIT

//! The tree that a parse builds: an arena of nodes that you walk by handle.

use crate::tokenizer as raw_tokens;
use crate::tree;

/// The kind of a node.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NodeKind {
    /// The document node, the parent of the DOCTYPE and of the root element.
    Document,
    /// A DOCTYPE: [`Node::name`], [`Node::public_id`] and [`Node::system_id`].
    Doctype,
    /// An element: [`Node::name`], [`Node::namespace`], [`Node::attributes`] and its children.
    Element,
    /// Text: [`Node::data`].
    Text,
    /// A comment: [`Node::data`].
    Comment,
    /// A processing instruction `<?target data>`: [`Node::name`] is its target and [`Node::data`] its data.
    ProcessingInstruction,
    /// The contents of a `template` element, a fragment that holds what the element's start and end tags enclose
    /// ([`Node::template_contents`]). A `template` element has no children of its own.
    TemplateContents,
}

/// The namespace of an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Namespace {
    /// `http://www.w3.org/1999/xhtml`
    Html,
    /// `http://www.w3.org/2000/svg`
    Svg,
    /// `http://www.w3.org/1998/Math/MathML`
    MathMl,
}

/// The namespace of an attribute: none for almost all of them, and for the few that the standard adjusts in SVG and
/// MathML content (`xlink:href`, `xml:lang`, `xmlns`, `xmlns:xlink`) the namespace of their prefix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttributeNamespace {
    None,
    /// `http://www.w3.org/1999/xlink`; the attribute's [`Attribute::name`] is the local name (`href` for `xlink:href`).
    XLink,
    /// `http://www.w3.org/XML/1998/namespace`
    Xml,
    /// `http://www.w3.org/2000/xmlns/`; the name is `xmlns` or the prefix (`xlink` for `xmlns:xlink`).
    Xmlns,
}

/// The quirks mode of a document, which the DOCTYPE decides.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuirksMode {
    NoQuirks,
    LimitedQuirks,
    Quirks,
}

/// Options of a parse.
#[derive(Clone, Copy, Debug, Default)]
pub struct Options {
    /// The standard's "scripting flag". No script is ever run. When it is set, a `noscript` element's content is read
    /// as text, as a browser that runs scripts reads it; when it is not (the default), as markup, which is the text
    /// that a reader without JavaScript should get.
    pub scripting: bool,
}

/// The element that a fragment is parsed as the content of (the standard's "context element", 13.4).
#[derive(Clone, Copy, Debug)]
pub struct Context<'a> {
    /// The element's name: ASCII letters in any case are lowercased. Must not be empty.
    pub name: &'a [u8],
    /// The element's namespace.
    pub namespace: Namespace,
}

/// A handle to a node of one [`Document`]. It is a small number, and means nothing for another document.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeId(u32);

impl NodeId {
    /// The handle's number: 1 for the document node, and then the nodes in the order in which the parser made them.
    /// It is at most [`Document::node_count`], so a table with an entry for each node can be indexed by it.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A parsed document or fragment. Nodes are kept in one arena, so the document is freed at once, and a node is a
/// `Copy` handle ([`Node`]) that borrows the document.
pub struct Document {
    tree: tree::Tree,
}

/// Parses `input` as a whole document, with scripting off. It never fails: every input has a tree.
///
/// ```
/// let doc = html5_parser::parse(b"<p>Hello <b>world");
/// assert_eq!(doc.dump(), "| <html>\n|   <head>\n|   <body>\n|     <p>\n|       \"Hello \"\n|       <b>\n|         \"world\"\n");
/// ```
pub fn parse(input: &[u8]) -> Document {
    parse_with(input, &Options::default())
}

/// Parses `input` as a whole document.
pub fn parse_with(input: &[u8], options: &Options) -> Document {
    if crate::tokens::has_cr(input) {
        let text = raw_tokens::newlines(input);
        Document { tree: tree::build(&text, options.scripting, b"", tree::HTML) }
    } else {
        Document { tree: tree::build(input, options.scripting, b"", tree::HTML) }
    }
}

/// Parses `input` as the content of `context`, as `innerHTML` does (the standard's fragment parsing algorithm). The
/// result's [`Document::root`] is a root element, and its children are the fragment's nodes.
///
/// # Panics
///
/// If the context's name is empty.
///
/// ```
/// use html5_parser::{Context, Namespace, Options};
/// let ctx = Context { name: b"tr", namespace: Namespace::Html };
/// let doc = html5_parser::parse_fragment(b"<td>1<td>2", &ctx, &Options::default());
/// let cells: Vec<_> = doc.root().children().map(|n| n.name()).collect();
/// assert_eq!(cells, [b"td", b"td"]);
/// ```
pub fn parse_fragment(input: &[u8], context: &Context<'_>, options: &Options) -> Document {
    assert!(!context.name.is_empty(), "a fragment's context element needs a name");
    let ns = match context.namespace {
        Namespace::Html => tree::HTML,
        Namespace::Svg => tree::SVG,
        Namespace::MathMl => tree::MATHML,
    };
    if crate::tokens::has_cr(input) {
        let text = raw_tokens::newlines(input);
        Document { tree: tree::build(&text, options.scripting, context.name, ns) }
    } else {
        Document { tree: tree::build(input, options.scripting, context.name, ns) }
    }
}

impl Document {
    /// The node whose children are the result: the document node for a document, and for a fragment the root element
    /// that the standard makes to hold it (an `html` element).
    pub fn root(&self) -> Node<'_> {
        let id = if self.tree.root != 0 { self.tree.root } else { tree::DOCUMENT };
        Node { doc: self, id }
    }

    /// Whether this is the result of [`parse_fragment`].
    pub fn is_fragment(&self) -> bool {
        self.tree.root != 0
    }

    /// The node for a handle, or `None` if the handle is not one of this document's.
    pub fn node(&self, id: NodeId) -> Option<Node<'_>> {
        if id.0 >= 1 && (id.0 as usize) < self.tree.n.len() / 16 {
            Some(Node { doc: self, id: id.0 })
        } else {
            None
        }
    }

    /// How many nodes the document has, the document node and a template's contents included.
    pub fn node_count(&self) -> usize {
        (self.tree.n.len() / 16).saturating_sub(1)
    }

    /// The quirks mode that the DOCTYPE set (a fragment has `NoQuirks`).
    pub fn quirks_mode(&self) -> QuirksMode {
        match self.tree.quirks {
            tree::NO_QUIRKS => QuirksMode::NoQuirks,
            tree::LIMITED_QUIRKS => QuirksMode::LimitedQuirks,
            _ => QuirksMode::Quirks,
        }
    }

    /// Word `field` of node `id`; 0 for a node or a field that does not exist.
    pub(crate) fn word(&self, id: u32, field: usize) -> u32 {
        if field < 16 {
            tree::get(&self.tree, id, field)
        } else {
            0
        }
    }

    pub(crate) fn bytes(&self, start: u32, end: u32) -> &[u8] {
        let (a, b) = (start as usize, end as usize);
        if a <= b && b <= self.tree.b.len() {
            &self.tree.b[a..b]
        } else {
            &[]
        }
    }
}

/// A node, borrowed from its document. It is `Copy`; two nodes are equal if they are the same node of the same
/// document.
#[derive(Clone, Copy)]
pub struct Node<'a> {
    doc: &'a Document,
    id: u32,
}

impl PartialEq for Node<'_> {
    fn eq(&self, other: &Node<'_>) -> bool {
        self.id == other.id
    }
}

impl Eq for Node<'_> {}

impl std::fmt::Debug for Node<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Node({:?} #{})", self.kind(), self.id)
    }
}

impl<'a> Node<'a> {
    /// The node's handle.
    pub fn id(&self) -> NodeId {
        NodeId(self.id)
    }

    /// The node's kind.
    pub fn kind(&self) -> NodeKind {
        match self.doc.word(self.id, tree::KIND) {
            tree::DOCTYPE_NODE => NodeKind::Doctype,
            tree::ELEMENT => NodeKind::Element,
            tree::TEXT => NodeKind::Text,
            tree::COMMENT_NODE => NodeKind::Comment,
            tree::PI_NODE => NodeKind::ProcessingInstruction,
            tree::CONTENTS => NodeKind::TemplateContents,
            _ => NodeKind::Document,
        }
    }

    /// An element's name: lowercase for an HTML element, and for an SVG element the name with the case that SVG gives
    /// it (`foreignObject`). A DOCTYPE's name (empty if it has none), or a processing instruction's target. Empty for
    /// any other node.
    pub fn name(&self) -> &'a [u8] {
        match self.kind() {
            NodeKind::Element | NodeKind::Doctype | NodeKind::ProcessingInstruction => {
                self.doc.bytes(self.doc.word(self.id, tree::START), self.doc.word(self.id, tree::END))
            }
            _ => &[],
        }
    }

    /// An element's namespace; `None` for any other node.
    pub fn namespace(&self) -> Option<Namespace> {
        if self.kind() != NodeKind::Element {
            return None;
        }
        match self.doc.word(self.id, tree::NS) {
            tree::SVG => Some(Namespace::Svg),
            tree::MATHML => Some(Namespace::MathMl),
            _ => Some(Namespace::Html),
        }
    }

    /// A text node's or comment's characters, and a processing instruction's data. Character references are decoded;
    /// the bytes of the input that are not UTF-8 are as they came. Empty for any other node.
    pub fn data(&self) -> &'a [u8] {
        match self.kind() {
            NodeKind::Text | NodeKind::Comment => {
                self.doc.bytes(self.doc.word(self.id, tree::START), self.doc.word(self.id, tree::END))
            }
            NodeKind::ProcessingInstruction => {
                self.doc.bytes(self.doc.word(self.id, tree::START2), self.doc.word(self.id, tree::END2))
            }
            _ => &[],
        }
    }

    /// A DOCTYPE's public identifier, if it has one.
    pub fn public_id(&self) -> Option<&'a [u8]> {
        if self.kind() == NodeKind::Doctype && self.doc.word(self.id, tree::MARKS) & tree::HAS_PUBLIC != 0 {
            Some(self.doc.bytes(self.doc.word(self.id, tree::START2), self.doc.word(self.id, tree::END2)))
        } else {
            None
        }
    }

    /// A DOCTYPE's system identifier, if it has one.
    pub fn system_id(&self) -> Option<&'a [u8]> {
        if self.kind() == NodeKind::Doctype && self.doc.word(self.id, tree::MARKS) & tree::HAS_SYSTEM != 0 {
            Some(self.doc.bytes(self.doc.word(self.id, tree::START3), self.doc.word(self.id, tree::END3)))
        } else {
            None
        }
    }

    /// An element's attributes, in the order that the tree builder gave them. Empty for any other node.
    pub fn attributes(&self) -> Attributes<'a> {
        let (first, end) = if self.kind() == NodeKind::Element {
            (self.doc.word(self.id, tree::START2), self.doc.word(self.id, tree::END2))
        } else {
            (0, 0)
        };
        Attributes { doc: self.doc, next: first as usize, end: end as usize }
    }

    /// The value of the attribute with no namespace whose name is `name`, compared without regard to the case of ASCII
    /// letters, or `None`. If there are several, the first.
    pub fn attribute(&self, name: &[u8]) -> Option<&'a [u8]> {
        for a in self.attributes() {
            if a.namespace == AttributeNamespace::None && a.name.eq_ignore_ascii_case(name) {
                return Some(a.value);
            }
        }
        None
    }

    /// The contents of a `template` element: a node of kind [`NodeKind::TemplateContents`] whose children are what
    /// the element encloses. `None` for any other node.
    pub fn template_contents(&self) -> Option<Node<'a>> {
        if self.kind() != NodeKind::Element || self.doc.word(self.id, tree::NS) != tree::HTML {
            return None;
        }
        self.at(self.doc.word(self.id, tree::CONTENT))
    }

    fn at(&self, id: u32) -> Option<Node<'a>> {
        if id == 0 {
            None
        } else {
            Some(Node { doc: self.doc, id })
        }
    }

    /// The parent, or `None` for the document node, and for the root of a template's contents.
    pub fn parent(&self) -> Option<Node<'a>> {
        self.at(self.doc.word(self.id, tree::PARENT))
    }

    /// The first child.
    pub fn first_child(&self) -> Option<Node<'a>> {
        self.at(self.doc.word(self.id, tree::FIRST))
    }

    /// The last child.
    pub fn last_child(&self) -> Option<Node<'a>> {
        self.at(self.doc.word(self.id, tree::LAST))
    }

    /// The next sibling.
    pub fn next_sibling(&self) -> Option<Node<'a>> {
        self.at(self.doc.word(self.id, tree::NEXT))
    }

    /// The previous sibling.
    pub fn previous_sibling(&self) -> Option<Node<'a>> {
        self.at(self.doc.word(self.id, tree::PREV))
    }

    /// The children, in order. (A `template` element's children are in [`Node::template_contents`].)
    pub fn children(&self) -> Children<'a> {
        Children { next: self.first_child(), fuel: self.doc.node_count() }
    }

    /// The descendants in document order (a node before its children), not the node itself. It does not enter a
    /// template's contents: walk those from [`Node::template_contents`].
    pub fn descendants(&self) -> Descendants<'a> {
        Descendants { root: *self, at: *self, fuel: self.doc.node_count().saturating_mul(2).saturating_add(2) }
    }
}

/// The children of a node ([`Node::children`]).
#[derive(Clone, Debug)]
pub struct Children<'a> {
    next: Option<Node<'a>>,
    // A tree that the parser built has no cycle (it is checked by the tests, not proved), but a walk that stops
    // after as many steps as there are nodes cannot loop even so.
    fuel: usize,
}

impl<'a> Iterator for Children<'a> {
    type Item = Node<'a>;

    fn next(&mut self) -> Option<Node<'a>> {
        if self.fuel == 0 {
            return None;
        }
        self.fuel -= 1;
        let here = self.next?;
        self.next = here.next_sibling();
        Some(here)
    }
}

/// The descendants of a node ([`Node::descendants`]).
#[derive(Clone, Debug)]
pub struct Descendants<'a> {
    root: Node<'a>,
    at: Node<'a>,
    fuel: usize,
}

impl<'a> Iterator for Descendants<'a> {
    type Item = Node<'a>;

    fn next(&mut self) -> Option<Node<'a>> {
        if self.fuel == 0 {
            return None;
        }
        self.fuel -= 1;
        if let Some(child) = self.at.first_child() {
            self.at = child;
            return Some(child);
        }
        let mut here = self.at;
        loop {
            if here == self.root {
                return None;
            }
            if let Some(sibling) = here.next_sibling() {
                self.at = sibling;
                return Some(sibling);
            }
            if self.fuel == 0 {
                return None;
            }
            self.fuel -= 1;
            here = here.parent()?;
        }
    }
}

/// An attribute of an element.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Attribute<'a> {
    pub namespace: AttributeNamespace,
    /// The name: lowercase for an HTML element, and for an SVG element's attribute the case that SVG gives it
    /// (`viewBox`). For a namespaced attribute, the local name.
    pub name: &'a [u8],
    /// The value, with its character references decoded.
    pub value: &'a [u8],
}

/// The attributes of an element ([`Node::attributes`]).
#[derive(Clone)]
pub struct Attributes<'a> {
    doc: &'a Document,
    next: usize,
    end: usize,
}

impl<'a> Iterator for Attributes<'a> {
    type Item = Attribute<'a>;

    fn next(&mut self) -> Option<Attribute<'a>> {
        let tree = &self.doc.tree;
        if self.next >= self.end || self.next >= tree.at.len() / 5 {
            return None;
        }
        let w = self.next * 5;
        self.next += 1;
        let namespace = match tree.at[w + tree::A_NS] {
            1 => AttributeNamespace::XLink,
            2 => AttributeNamespace::Xml,
            3 => AttributeNamespace::Xmlns,
            _ => AttributeNamespace::None,
        };
        Some(Attribute {
            namespace,
            name: self.doc.bytes(tree.at[w + tree::A_NAME], tree.at[w + tree::A_NAME_END]),
            value: self.doc.bytes(tree.at[w + tree::A_VALUE], tree.at[w + tree::A_VALUE_END]),
        })
    }
}
