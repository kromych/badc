
va_copy_under_pressure.x64:	file format elf64-x86-64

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

<f>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x118, %rsp            # imm = 0x118
               	movq	%rdi, -0x110(%rbp)
               	movq	%rsi, -0x108(%rbp)
               	movq	%rdx, -0x100(%rbp)
               	movq	%rcx, -0xf8(%rbp)
               	movq	%r8, -0xf0(%rbp)
               	movq	%r9, -0xe8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xe0(%rbp)
               	movups	%xmm1, -0xd0(%rbp)
               	movups	%xmm2, -0xc0(%rbp)
               	movups	%xmm3, -0xb0(%rbp)
               	movups	%xmm4, -0xa0(%rbp)
               	movups	%xmm5, -0x90(%rbp)
               	movups	%xmm6, -0x80(%rbp)
               	movups	%xmm7, -0x70(%rbp)
               	pushq	%r15
               	pushq	%r14
               	pushq	%r13
               	pushq	%r12
               	pushq	%rbx
               	movq	-0x110(%rbp), %rax
               	leaq	(%rax,%rax,2), %r10
               	movq	%r10, 0xf8(%rsp)
               	leaq	0xb(%rax), %rsi
               	imulq	$0x7, %rax, %rdi
               	leaq	-0x2(%rax), %r8
               	imulq	$0xd, %rax, %r9
               	leaq	0x1d(%rax), %r10
               	movq	%rax, %r11
               	shlq	$0x2, %r11
               	leaq	0x29(%rax), %rbx
               	leaq	(%rax,%rax,8), %r14
               	leaq	0x35(%rax), %r15
               	leaq	(%rax,%rax,4), %r13
               	leaq	0x3d(%rax), %r12
               	movq	%r10, 0xf0(%rsp)
               	imulq	$0xf, %rax, %r10
               	movq	%r10, 0x108(%rsp)
               	leaq	0x3(%rax), %r10
               	movq	%r10, 0x100(%rsp)
               	leaq	-0x30(%rbp), %rcx
               	leaq	-0x110(%rbp), %rax
               	movl	$0x8, (%rcx)
               	movl	$0x30, 0x4(%rcx)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rcx)
               	leaq	-0x110(%rbp), %r10
               	movq	%r10, 0x10(%rcx)
               	leaq	-0x18(%rbp), %rcx
               	leaq	-0x30(%rbp), %rax
               	pushq	%rdx
               	movq	(%rax), %rdx
               	movq	%rdx, (%rcx)
               	movq	0x8(%rax), %rdx
               	movq	%rdx, 0x8(%rcx)
               	movq	0x10(%rax), %rdx
               	movq	%rdx, 0x10(%rcx)
               	popq	%rdx
               	leaq	-0x18(%rbp), %rax
               	movq	%r11, 0xe8(%rsp)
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
               	movq	(%rax), %rdx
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
               	movq	(%rax), %rcx
               	leaq	-0x18(%rbp), %rax
               	leaq	-0x30(%rbp), %rax
               	movq	0xf8(%rsp), %rax
               	addq	%rsi, %rax
               	addq	%rdi, %rax
               	addq	%r8, %rax
               	addq	%r9, %rax
               	movq	0xf0(%rsp), %r10
               	addq	%r10, %rax
               	movq	0xe8(%rsp), %r11
               	addq	%r11, %rax
               	addq	%rbx, %rax
               	addq	%r14, %rax
               	addq	%r15, %rax
               	addq	%r13, %rax
               	addq	%r12, %rax
               	addq	0x108(%rsp), %rax
               	addq	0x100(%rsp), %rax
               	addq	%rdx, %rax
               	addq	%rcx, %rax
               	popq	%rbx
               	popq	%r12
               	popq	%r13
               	popq	%r14
               	popq	%r15
               	leave
               	retq

<main>:
               	pushq	%rax
               	movl	$0x2, %edi
               	movl	$0xa, %esi
               	movl	$0x14, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%ecx, %ecx
               	movl	$0x1, %edx
               	cmpq	$0x160, %rax            # imm = 0x160
               	cmovneq	%rdx, %rcx
               	movq	%rcx, %rax
               	popq	%r11
               	retq
