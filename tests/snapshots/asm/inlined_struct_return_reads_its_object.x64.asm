
inlined_struct_return_reads_its_object.x64:	file format elf64-x86-64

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

<pair>:
               	movq	(%rdi), %rax
               	testb	$0x1, %al
               	je	<addr>
               	orq	$0x1, %rdi
               	movq	(%rsi), %rax
               	testb	$0x1, %al
               	je	<addr>
               	orq	$0x1, %rsi
               	xorq	%rsi, %rdi
               	movq	%rdi, %rax
               	retq
               	incq	%rax
               	movq	%rax, (%rsi)
               	jmp	<addr>
               	incq	%rax
               	movq	%rax, (%rdi)
               	jmp	<addr>

<walk>:
               	movq	(%rdi), %rax
               	testb	$0x1, %al
               	je	<addr>
               	movq	%rdi, %rcx
               	orq	$0x1, %rcx
               	subq	%rdi, %rcx
               	leaq	0x8(%rdi), %rax
               	movq	(%rax), %rdx
               	testb	$0x1, %dl
               	je	<addr>
               	movq	%rax, %rdx
               	orq	$0x1, %rdx
               	subq	%rax, %rdx
               	addq	%rcx, %rdx
               	leaq	0x10(%rdi), %rax
               	movq	(%rax), %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	%rax, %rcx
               	orq	$0x1, %rcx
               	subq	%rax, %rcx
               	addq	%rcx, %rdx
               	leaq	0x18(%rdi), %rax
               	movq	(%rax), %rcx
               	testb	$0x1, %cl
               	je	<addr>
               	movq	%rax, %rcx
               	orq	$0x1, %rcx
               	subq	%rax, %rcx
               	leaq	(%rdx,%rcx), %rax
               	retq
               	incq	%rcx
               	movq	%rcx, (%rax)
               	movq	%rax, %rcx
               	jmp	<addr>
               	incq	%rcx
               	movq	%rcx, (%rax)
               	movq	%rax, %rcx
               	jmp	<addr>
               	incq	%rdx
               	movq	%rdx, (%rax)
               	movq	%rax, %rdx
               	jmp	<addr>
               	incq	%rax
               	movq	%rax, (%rdi)
               	movq	%rdi, %rcx
               	jmp	<addr>

<main>:
               	subq	$0x28, %rsp
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%rdi)
               	movups	0x10(%rax), %xmm14
               	movups	%xmm14, 0x10(%rdi)
               	leaq	0x8(%rdi), %rsi
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	movq	%rdi, %rcx
               	orq	$0x1, %rcx
               	leaq	0x8(%rdi), %rdx
               	xorq	%rdx, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x28, %rsp
               	retq
               	cmpq	$0x1, (%rsp)
               	jne	<addr>
               	cmpq	$0x3, 0x8(%rsp)
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x28, %rsp
               	retq
               	movl	$0x4, %esi
               	callq	<addr>
               	cmpq	$0x3, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x28, %rsp
               	retq
               	cmpq	$0x1, (%rsp)
               	jne	<addr>
               	cmpq	$0x3, 0x8(%rsp)
               	jne	<addr>
               	cmpq	$0x3, 0x10(%rsp)
               	jne	<addr>
               	cmpq	$0x5, 0x18(%rsp)
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x28, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x28, %rsp
               	retq
