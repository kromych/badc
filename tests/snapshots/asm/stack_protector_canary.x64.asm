
stack_protector_canary.x64:	file format elf64-x86-64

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

<variadic>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xf0, %rsp
               	movq	%rdi, -0xf0(%rbp)
               	movq	%rsi, -0xe8(%rbp)
               	movq	%rdx, -0xe0(%rbp)
               	movq	%rcx, -0xd8(%rbp)
               	movq	%r8, -0xd0(%rbp)
               	movq	%r9, -0xc8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xc0(%rbp)
               	movups	%xmm1, -0xb0(%rbp)
               	movups	%xmm2, -0xa0(%rbp)
               	movups	%xmm3, -0x90(%rbp)
               	movups	%xmm4, -0x80(%rbp)
               	movups	%xmm5, -0x70(%rbp)
               	movups	%xmm6, -0x60(%rbp)
               	movups	%xmm7, -0x50(%rbp)
               	movq	%fs:0x28, %r11
               	movq	%r11, -0x8(%rbp)
               	xorl	%r11d, %r11d
               	movl	-0xf0(%rbp), %eax
               	movsbq	%al, %rsi
               	leaq	-0x40(%rbp), %rdi
               	movl	$0x18, %edx
               	callq	<addr>
               	leaq	-0x28(%rbp), %rax
               	leaq	-0xf0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xf0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	xorl	%eax, %eax
               	xorl	%ecx, %ecx
               	cmpl	-0xf0(%rbp), %eax
               	jge	<addr>
               	leaq	-0x28(%rbp), %rdx
               	movq	%rdx, %r11
               	movl	(%r11), %r10d
               	cmpq	$0x30, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x8, (%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rdx
               	addl	(%rdx), %ecx
               	incl	%eax
               	cmpl	-0xf0(%rbp), %eax
               	jl	<addr>
               	leaq	-0x28(%rbp), %rax
               	movsbq	-0x40(%rbp), %rax
               	addl	%ecx, %eax
               	movq	%fs:0x28, %r11
               	cmpq	-0x8(%rbp), %r11
               	je	<addr>
               	callq	<addr>
               	xorl	%r11d, %r11d
               	leave
               	retq

<main>:
               	pushq	%rax
               	movl	$0x3, %edi
               	movl	$0xa, %esi
               	movl	$0x14, %edx
               	movl	$0x1e, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x3f, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
