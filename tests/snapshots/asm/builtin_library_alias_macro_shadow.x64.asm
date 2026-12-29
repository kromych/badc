
builtin_library_alias_macro_shadow.x64:	file format elf64-x86-64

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

<__fortify_strlen>:
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rdi,%rax)
               	je	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rdi,%rax)
               	jne	<addr>
               	addl	$0x1, <rip> # <addr>
               	retq

<main>:
               	subq	$0x18, %rsp
               	leaq	<rip>, %rcx # <addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	cmpb	$0x0, (%rcx,%rax)
               	je	<addr>
               	incq	%rax
               	cmpb	$0x0, (%rcx,%rax)
               	jne	<addr>
               	addl	$0x1, <rip> # <addr>
               	cmpq	$0x5, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	cmpl	$0x1, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	movq	%rcx, %rsi
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x5, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x65, %esi
               	movl	$0x5, %edx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	leaq	0x1(%rdi), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x5, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x6c, %esi
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x2, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	movl	$0x6c, %esi
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x3, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x2, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	addq	$0x2, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x11, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x4, %rax
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	cmpq	$0x2, %rax
               	je	<addr>
               	movl	$0x13, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rdi # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	cmpq	%rdi, %rax
               	jne	<addr>
               	cmpb	$0x6f, <rip> # <addr>
               	je	<addr>
               	movl	$0x15, %eax
               	addq	$0x18, %rsp
               	retq
               	movb	$0x0, <rip> # <addr>
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x3, %edx
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	cmpq	%rdi, %rax
               	jne	<addr>
               	cmpb	$0x6c, <rip> # <addr>
               	je	<addr>
               	movl	$0x16, %eax
               	addq	$0x18, %rsp
               	retq
               	movb	$0x0, <rip> # <addr>
               	leaq	<rip>, %rsi # <addr>
               	callq	<addr>
               	leaq	<rip>, %rdi # <addr>
               	cmpq	%rdi, %rax
               	jne	<addr>
               	cmpb	$0x78, <rip> # <addr>
               	je	<addr>
               	movl	$0x17, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rsi # <addr>
               	movl	$0x1, %edx
               	callq	<addr>
               	leaq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rax
               	jne	<addr>
               	cmpb	$0x79, <rip> # <addr>
               	je	<addr>
               	movl	$0x18, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x8, %edi
               	callq	<addr>
               	movq	%rax, %rdi
               	testq	%rdi, %rdi
               	jne	<addr>
               	movl	$0x1c, %eax
               	addq	$0x18, %rsp
               	retq
               	movb	$0x61, (%rdi)
               	movl	$0x10, %esi
               	callq	<addr>
               	movq	%rax, %rdi
               	testq	%rdi, %rdi
               	je	<addr>
               	cmpb	$0x61, (%rdi)
               	je	<addr>
               	movl	$0x1d, %eax
               	addq	$0x18, %rsp
               	retq
               	callq	<addr>
               	leaq	0x8(%rsp), %rax
               	movq	$0x0, (%rax)
               	testq	%rax, %rax
               	je	<addr>
               	cmpb	$0x0, 0x8(%rsp)
               	je	<addr>
               	movl	$0x1e, %eax
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x18, %rsp
               	retq
