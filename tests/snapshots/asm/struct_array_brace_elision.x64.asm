
struct_array_brace_elision.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	subq	$0x38, %rsp
               	leaq	(%rsp), %rax
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%rax)
               	movups	%xmm14, 0x10(%rax)
               	movups	%xmm14, 0x20(%rax)
               	leaq	<rip>, %rdx # <addr>
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rdx, %rcx
               	cmpl	$0x0, (%rcx)
               	jne	<addr>
               	nopw	%cs:(%rax,%rax)
               	cmpl	$0x0, 0x4(%rcx)
               	jne	<addr>
               	cmpl	$0x0, 0x8(%rcx)
               	jne	<addr>
               	cmpl	$0x0, 0xc(%rcx)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	leaq	(%rsp), %rdx
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	shlq	$0x4, %rcx
               	addq	%rdx, %rcx
               	cmpl	$0x0, (%rcx)
               	jne	<addr>
               	nop
               	cmpl	$0x0, 0x4(%rcx)
               	jne	<addr>
               	cmpl	$0x0, 0x8(%rcx)
               	jne	<addr>
               	cmpl	$0x0, 0xc(%rcx)
               	jne	<addr>
               	incq	%rax
               	cmpl	$0x3, %eax
               	jl	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpl	$0x7, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x8, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpl	$0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x4, <rip> # <addr>
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpl	$0x5, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x38, %rsp
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x38, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x2, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x1, %eax
               	addq	$0x38, %rsp
               	retq
