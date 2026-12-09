
flex_array_member_static_init.x64:	file format elf64-x86-64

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
               	cmpq	$0x9, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	xorl	%eax, %eax
               	cmpb	$-0x1, <rip> # <addr>
               	je	<addr>
               	addl	$0xa, %eax
               	retq
               	movl	$0x1, %eax
               	cmpb	$-0x1, <rip> # <addr>
               	jne	<addr>
               	movl	$0x2, %edx
               	cmpb	$-0x2, <rip> # <addr>
               	je	<addr>
               	movq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x3, %esi
               	cmpb	$-0x2, <rip> # <addr>
               	je	<addr>
               	movq	%rsi, %rax
               	jmp	<addr>
               	movl	$0x4, %edi
               	cmpb	$0x5, <rip> # <addr>
               	je	<addr>
               	movq	%rdi, %rax
               	jmp	<addr>
               	movl	$0x5, %ecx
               	cmpb	$0x6, <rip> # <addr>
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x6, %ecx
               	cmpb	$0x7, <rip> # <addr>
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	movl	$0x7, %ecx
               	cmpb	$0x8, <rip> # <addr>
               	je	<addr>
               	movq	%rcx, %rax
               	jmp	<addr>
               	cmpl	$0x5, <rip> # <addr>
               	je	<addr>
               	movl	$0x14, %eax
               	retq
               	xorl	%ecx, %ecx
               	cmpb	$0x68, <rip> # <addr>
               	je	<addr>
               	leal	0x1e(%rcx), %eax
               	retq
               	cmpb	$0x65, <rip> # <addr>
               	je	<addr>
               	movq	%rax, %rcx
               	jmp	<addr>
               	cmpb	$0x6c, <rip> # <addr>
               	je	<addr>
               	movq	%rdx, %rcx
               	jmp	<addr>
               	cmpb	$0x6c, <rip> # <addr>
               	je	<addr>
               	movq	%rsi, %rcx
               	jmp	<addr>
               	cmpb	$0x6f, <rip> # <addr>
               	je	<addr>
               	movq	%rdi, %rcx
               	jmp	<addr>
               	movl	$0x5, %ecx
               	cmpb	$0x0, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x12345678, <rip> # imm = 0x12345678
                                                # <addr>
               	je	<addr>
               	movl	$0x28, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x32, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	nopw	(%rax,%rax)
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x33, %eax
               	retq
               	leaq	<rip>, %rax # <addr>
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x34, %eax
               	retq
               	addq	$0x18, %rax
               	cmpq	%rax, <rip> # <addr>
               	je	<addr>
               	movl	$0x35, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x36, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	nopl	(%rax)
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x37, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x38, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x39, %eax
               	retq
               	cmpq	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x3a, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	nopw	(%rax,%rax)
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x3c, %eax
               	retq
               	cmpl	$0x7, <rip> # <addr>
               	je	<addr>
               	movl	$0x3d, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x3e, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x3f, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x40, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	<rip>, %rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	je	<addr>
               	movsbq	(%rcx), %rsi
               	cmpl	%esi, %edx
               	jne	<addr>
               	incq	%rax
               	incq	%rcx
               	movsbq	(%rax), %rdx
               	testq	%rdx, %rdx
               	jne	<addr>
               	movsbq	(%rax), %rax
               	movsbq	(%rcx), %rcx
               	cmpl	%ecx, %eax
               	je	<addr>
               	movl	$0x41, %eax
               	retq
               	xorl	%eax, %eax
               	retq
