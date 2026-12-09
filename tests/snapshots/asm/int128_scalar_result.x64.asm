
int128_scalar_result.x64:	file format elf64-x86-64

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

<via_variadic>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xd0, %rsp
               	movq	%rdi, -0xd0(%rbp)
               	movq	%rsi, -0xc8(%rbp)
               	movq	%rdx, -0xc0(%rbp)
               	movq	%rcx, -0xb8(%rbp)
               	movq	%r8, -0xb0(%rbp)
               	movq	%r9, -0xa8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xa0(%rbp)
               	movups	%xmm1, -0x90(%rbp)
               	movups	%xmm2, -0x80(%rbp)
               	movups	%xmm3, -0x70(%rbp)
               	movups	%xmm4, -0x60(%rbp)
               	movups	%xmm5, -0x50(%rbp)
               	movups	%xmm6, -0x40(%rbp)
               	movups	%xmm7, -0x30(%rbp)
               	leaq	-0x18(%rbp), %rax
               	leaq	-0xd0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	leaq	-0x18(%rbp), %rax
               	movq	%rax, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x30, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x8, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rax
               	movl	(%rax), %eax
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x30, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x8, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rcx
               	movl	(%rcx), %ecx
               	movl	%ecx, <rip> # <addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<main>:
               	subq	$0x18, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbp
               	pushq	%rbx
               	movq	<rip>, %rbx # <addr>
               	xorl	%r15d, %r15d
               	movq	<rip>, %r14 # <addr>
               	orq	%r15, %r14
               	movq	<rip>, %rbp # <addr>
               	movq	<rip>, %rax # <addr>
               	orq	%rax, %r15
               	cmpq	%rbx, %rbp
               	setb	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rbx, %rbp
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	%r14, %r15
               	setb	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	orl	%eax, %esi
               	movl	$0x2, %edi
               	movl	$0x4d, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x4d, <rip> # <addr>
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	cmpq	%rbp, %rbx
               	setb	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rbp, %rbx
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	%r15, %r14
               	setb	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	orl	%eax, %esi
               	movl	$0x2, %edi
               	movl	$0x4d, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x4d, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	movl	$0x4d, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x4d, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2, %edi
               	xorl	%esi, %esi
               	movl	$0x4d, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	cmpl	$0x4d, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2, %edi
               	movl	$0x1, %esi
               	movl	$0x4d, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x4d, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	cmpq	%rbp, %rbx
               	setb	%sil
               	movzbq	%sil, %rsi
               	cmpq	%rbp, %rbx
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	%r15, %r14
               	setb	%cl
               	movzbq	%cl, %rcx
               	andl	%ecx, %eax
               	orl	%eax, %esi
               	xorl	$0x1, %esi
               	movl	$0x2, %edi
               	movl	$0x4d, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	cmpl	$0x4d, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	cmpq	%rbx, %rbp
               	setb	%al
               	movzbq	%al, %rax
               	cmpq	%rbx, %rbp
               	sete	%cl
               	movzbq	%cl, %rcx
               	cmpq	%r14, %r15
               	setb	%dl
               	movzbq	%dl, %rdx
               	andq	%rdx, %rcx
               	orq	%rcx, %rax
               	leal	(%rax,%rax,2), %ecx
               	cmpl	$0x3, %ecx
               	jne	<addr>
               	movq	%r14, %rcx
               	xorq	%r15, %rcx
               	movq	%rbx, %rdx
               	xorq	%rbp, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	sete	%cl
               	movzbq	%cl, %rcx
               	leal	(%rcx,%rcx,2), %ecx
               	testl	%ecx, %ecx
               	je	<addr>
               	movl	$0x7, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movq	%r14, %rcx
               	orq	%rbx, %rcx
               	testq	%rcx, %rcx
               	je	<addr>
               	testq	%rax, %rax
               	je	<addr>
               	leaq	0x20(%rsp), %rax
               	leaq	<rip>, %rcx
               	movups	(%rcx), %xmm14
               	movups	%xmm14, (%rax)
               	movq	%r14, %rcx
               	xorq	%r15, %rcx
               	movq	%rbx, %rdx
               	xorq	%rbp, %rdx
               	orq	%rdx, %rcx
               	testq	%rcx, %rcx
               	setne	%cl
               	movzbq	%cl, %rcx
               	cmpl	$0x1e, 0x24(%rsp,%rcx,4)
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	movq	%rax, %rdx
               	leaq	0x1(%rax), %rsi
               	cmpq	%rax, %rsi
               	setb	%al
               	movzbq	%al, %rax
               	addq	%rax, %rcx
               	incl	%edx
               	movq	%rsi, %rax
               	testq	%rcx, %rcx
               	sete	%sil
               	movzbq	%sil, %rsi
               	cmpq	$0x5, %rax
               	setb	%dil
               	movzbq	%dil, %rdi
               	andq	%rdi, %rsi
               	testq	%rsi, %rsi
               	jne	<addr>
               	cmpl	$0x5, %edx
               	jne	<addr>
               	xorq	$0x5, %rax
               	orq	%rcx, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	cmpq	%rbp, %rbx
               	setb	%cl
               	movzbq	%cl, %rcx
               	cmpq	%rbp, %rbx
               	sete	%al
               	movzbq	%al, %rax
               	cmpq	%r15, %r14
               	setb	%dl
               	movzbq	%dl, %rdx
               	andl	%edx, %eax
               	orl	%eax, %ecx
               	testl	%ecx, %ecx
               	jne	<addr>
               	xorl	%eax, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0xf, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x9, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
               	movl	$0x8, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r14
               	popq	%r15
               	addq	$0x18, %rsp
               	retq
