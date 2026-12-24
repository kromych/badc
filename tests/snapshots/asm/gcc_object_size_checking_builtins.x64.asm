
gcc_object_size_checking_builtins.x64:	file format elf64-x86-64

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

<caught>:
               	pushq	%rax
               	xorl	%edi, %edi
               	callq	<addr>
               	ud2

<vsp>:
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
               	leaq	-0xc0(%rbp), %rcx
               	movl	$0x18, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0xd0(%rbp), %rdi
               	movq	-0xc8(%rbp), %rdx
               	movq	-0xc0(%rbp), %rcx
               	movl	$0x1, %esi
               	leaq	-0x18(%rbp), %r8
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<vsnp>:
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
               	leaq	-0xb8(%rbp), %rcx
               	movl	$0x20, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xd0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	movq	-0xd0(%rbp), %rdi
               	movq	-0xc8(%rbp), %rsi
               	movq	-0xc0(%rbp), %rcx
               	movq	-0xb8(%rbp), %r8
               	movl	$0x1, %edx
               	leaq	-0x18(%rbp), %r9
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<vp>:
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
               	movq	-0xd0(%rbp), %rsi
               	movl	$0x1, %edi
               	leaq	-0x18(%rbp), %rdx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<vfp>:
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
               	movq	<rip>, %rax # <addr>
               	movq	(%rax), %rdi
               	movq	-0xd0(%rbp), %rdx
               	movl	$0x1, %esi
               	leaq	-0x18(%rbp), %rcx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<main>:
               	subq	$0x38, %rsp
               	movq	$0x5, 0x20(%rsp)
               	movq	$0x11, 0x28(%rsp)
               	movq	0x20(%rsp), %rdx
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x10, %ecx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	cmpq	%rdi, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	(%rsp), %rsi
               	leaq	0x1(%rsi), %rdi
               	movq	0x20(%rsp), %rdx
               	movl	$0xf, %ecx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	leaq	0x1(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi
               	movl	$0x6, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	0x20(%rsp), %rdx
               	leaq	(%rsp), %rdi
               	movl	$0x78, %esi
               	movl	$0x10, %ecx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	cmpq	%rdi, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi
               	movl	$0x6, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	cmpq	%rdi, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	cmpq	%rdi, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x10, %edx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	leaq	0x2(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	0x20(%rsp), %rdx
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x10, %ecx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	cmpq	%rdi, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	0x20(%rsp), %rdx
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x10, %ecx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	leaq	0x2(%rdi), %rcx
               	cmpq	%rcx, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi
               	movl	$0x5, %edx
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x2, %edx
               	movl	$0x10, %ecx
               	callq	<addr>
               	leaq	(%rsp), %rdi
               	cmpq	%rdi, %rax
               	jne	<addr>
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xa, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	movl	$0x1, %esi
               	movl	$0x10, %edx
               	leaq	<rip>, %rcx
               	movl	$0x2a, %r8d
               	leaq	<rip>, %r9
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x5, %rax
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xb, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	movl	$0x4, %esi
               	movl	$0x1, %edx
               	movl	$0x10, %ecx
               	leaq	<rip>, %r8
               	movl	$0x3039, %r9d           # imm = 0x3039
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	cmpq	$0x5, %rax
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xc, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	movl	$0x10, %esi
               	leaq	<rip>, %rdx
               	movl	$0xff, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xd, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	(%rsp), %rdi
               	movl	$0x3, %esi
               	movl	$0x10, %edx
               	leaq	<rip>, %rcx
               	leaq	<rip>, %r8
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x4, %eax
               	jne	<addr>
               	leaq	(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xe, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x1, %edi
               	leaq	<rip>, %rsi
               	leaq	<rip>, %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	(%rax), %rdi
               	movl	$0x1, %esi
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rcx
               	movb	$0x0, %al
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0xf, %eax
               	addq	$0x38, %rsp
               	retq
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	testl	%eax, %eax
               	jne	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movb	$0x0, %al
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x10, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	0x20(%rsp), %rdx
               	leaq	0x10(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x10, %ecx
               	callq	<addr>
               	leaq	0x10(%rsp), %rdi
               	leaq	0x5(%rdi), %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x11, %eax
               	addq	$0x38, %rsp
               	retq
               	movq	0x20(%rsp), %rcx
               	leaq	<rip>, %rsi
               	movl	$0x3a, %edx
               	movl	$0x10, %r8d
               	callq	<addr>
               	leaq	0x10(%rsp), %rcx
               	addq	$0x3, %rcx
               	cmpq	%rcx, %rax
               	je	<addr>
               	movl	$0x12, %eax
               	addq	$0x38, %rsp
               	retq
               	movl	$0x6, %edi
               	leaq	-<rip>, %rsi # <addr>
               	callq	<addr>
               	movl	$0x5, %edi
               	leaq	-<rip>, %rsi # <addr>
               	callq	<addr>
               	movq	0x28(%rsp), %rdx
               	leaq	(%rsp), %rdi
               	leaq	0x10(%rsp), %rsi
               	movl	$0x10, %ecx
               	callq	<addr>
               	movl	$0x1e, %eax
               	movl	$0x1f, %ecx
               	cmpb	$0x0, (%rsp)
               	cmovneq	%rcx, %rax
               	addq	$0x38, %rsp
               	retq
