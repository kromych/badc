
gcc_va_arg_pack_builtins.x64:	file format elf64-x86-64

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

<sum>:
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
               	xorl	%eax, %eax
               	movq	%rax, %rcx
               	cmpl	-0xd0(%rbp), %eax
               	jge	<addr>
               	leaq	-0x18(%rbp), %rdx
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
               	cmpl	-0xd0(%rbp), %eax
               	jl	<addr>
               	leaq	-0x18(%rbp), %rax
               	movq	%rcx, %rax
               	leave
               	retq

<dsum>:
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
               	xorl	%eax, %eax
               	xorps	%xmm0, %xmm0
               	cmpl	-0xd0(%rbp), %eax
               	jge	<addr>
               	leaq	-0x18(%rbp), %rcx
               	movq	%rcx, %r11
               	movl	0x4(%r11), %r10d
               	cmpq	$0xb0, %r10
               	jae	<addr>
               	addq	0x10(%r11), %r10
               	addl	$0x10, 0x4(%r11)
               	jmp	<addr>
               	movq	0x8(%r11), %r10
               	addq	$0x8, 0x8(%r11)
               	movq	%r10, %rcx
               	vaddsd	(%rcx), %xmm0, %xmm0
               	incl	%eax
               	cmpl	-0xd0(%rbp), %eax
               	jl	<addr>
               	leaq	-0x18(%rbp), %rax
               	leave
               	retq

<records>:
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0xe0, %rsp
               	movq	%rdi, -0xe0(%rbp)
               	movq	%rsi, -0xd8(%rbp)
               	movq	%rdx, -0xd0(%rbp)
               	movq	%rcx, -0xc8(%rbp)
               	movq	%r8, -0xc0(%rbp)
               	movq	%r9, -0xb8(%rbp)
               	testb	%al, %al
               	je	<addr>
               	movups	%xmm0, -0xb0(%rbp)
               	movups	%xmm1, -0xa0(%rbp)
               	movups	%xmm2, -0x90(%rbp)
               	movups	%xmm3, -0x80(%rbp)
               	movups	%xmm4, -0x70(%rbp)
               	movups	%xmm5, -0x60(%rbp)
               	movups	%xmm6, -0x50(%rbp)
               	movups	%xmm7, -0x40(%rbp)
               	leaq	-0x30(%rbp), %rax
               	leaq	-0xe0(%rbp), %rcx
               	movl	$0x8, (%rax)
               	movl	$0x30, 0x4(%rax)
               	leaq	0x10(%rbp), %r10
               	movq	%r10, 0x8(%rax)
               	leaq	-0xe0(%rbp), %r10
               	movq	%r10, 0x10(%rax)
               	leaq	-0x30(%rbp), %rax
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
               	movl	(%rax), %ecx
               	movl	0x4(%rax), %eax
               	leaq	-0x30(%rbp), %rdx
               	movq	%rdx, %r11
               	movq	0x8(%r11), %r10
               	addq	$0x18, 0x8(%r11)
               	movq	%r10, %rdx
               	leaq	-0x18(%rbp), %rsi
               	movups	(%rdx), %xmm14
               	movups	%xmm14, (%rsi)
               	movq	0x10(%rdx), %r10
               	movq	%r10, 0x10(%rsi)
               	leaq	-0x30(%rbp), %rdx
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
               	movl	(%rdx), %edx
               	leaq	-0x30(%rbp), %rsi
               	imull	$0x3e8, %ecx, %ecx      # imm = 0x3E8
               	imull	$0x64, %eax, %eax
               	addl	%ecx, %eax
               	movsd	-0x18(%rbp), %xmm0
               	movsd	-0x10(%rbp), %xmm1
               	addsd	%xmm1, %xmm0
               	movsd	-0x8(%rbp), %xmm1
               	addsd	%xmm1, %xmm0
               	cvttsd2si	%xmm0, %rcx
               	imull	$0xa, %ecx, %ecx
               	addl	%ecx, %eax
               	addl	%edx, %eax
               	addl	-0xe0(%rbp), %eax
               	leave
               	retq

<main>:
               	subq	$0x68, %rsp
               	subq	$0x30, %rsp
               	movl	$0x3, %edi
               	movl	$0xa, %esi
               	movl	$0x14, %edx
               	movl	$0x1e, %ecx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x3c, %eax
               	jne	<addr>
               	xorl	%edi, %edi
               	movb	$0x0, %al
               	callq	<addr>
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x30, %rsp
               	addq	$0x68, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movsd	<rip>, %xmm1
               	movl	$0x2, %edi
               	movb	$0x2, %al
               	callq	<addr>
               	ucomisd	<rip>, %xmm0
               	jp	<addr>
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x30, %rsp
               	addq	$0x68, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	leaq	0x50(%rsp), %rdi
               	movl	$0x40, %esi
               	leaq	<rip>, %rdx
               	movl	$0x7, %ecx
               	leaq	<rip>, %r8
               	movb	$0x1, %al
               	callq	<addr>
               	cmpl	$0x9, %eax
               	jne	<addr>
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x30, %rsp
               	addq	$0x68, %rsp
               	retq
               	leaq	0x50(%rsp), %rdi
               	movl	$0x40, %esi
               	leaq	<rip>, %rdx
               	movl	$0x68, %ecx
               	movl	$0x69, %r8d
               	movl	$0x2a, %r9d
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x4, %eax
               	jne	<addr>
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x30, %rsp
               	addq	$0x68, %rsp
               	retq
               	leaq	0x50(%rsp), %rdi
               	movl	$0x40, %esi
               	leaq	<rip>, %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x5, %eax
               	jne	<addr>
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x30, %rsp
               	addq	$0x68, %rsp
               	retq
               	movsd	<rip>, %xmm0
               	movq	$0x3, (%rsp)
               	movq	$0x4, 0x8(%rsp)
               	movq	$0x5, 0x10(%rsp)
               	movq	$0x6, 0x18(%rsp)
               	movq	$0x7, 0x20(%rsp)
               	movq	$0x8, 0x28(%rsp)
               	leaq	0x50(%rsp), %rdi
               	movl	$0x40, %esi
               	leaq	<rip>, %rdx
               	movabsq	$0x10000000000, %rcx    # imm = 0x10000000000
               	movl	$0x1, %r8d
               	movl	$0x2, %r9d
               	movb	$0x1, %al
               	callq	<addr>
               	testl	%eax, %eax
               	jl	<addr>
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x30, %rsp
               	addq	$0x68, %rsp
               	retq
               	leaq	0x38(%rsp), %r9
               	leaq	<rip>, %rax
               	movups	(%rax), %xmm14
               	movups	%xmm14, (%r9)
               	movq	0x10(%rax), %r10
               	movq	%r10, 0x10(%r9)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	0x10(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	xorl	%edi, %edi
               	movabsq	$0x400000003, %rsi      # imm = 0x400000003
               	movl	$0x7, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0xd81, %eax            # imm = 0xD81
               	je	<addr>
               	movl	$0x8, %eax
               	addq	$0x30, %rsp
               	addq	$0x68, %rsp
               	retq
               	leaq	0x50(%rsp), %rdi
               	movl	$0x40, %esi
               	leaq	<rip>, %rdx
               	movl	$0x1, %ecx
               	movl	$0x2, %r8d
               	movb	$0x0, %al
               	callq	<addr>
               	cmpl	$0x2, %eax
               	jne	<addr>
               	leaq	0x50(%rsp), %rdi
               	leaq	<rip>, %rsi
               	callq	<addr>
               	movslq	%eax, %rax
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x9, %eax
               	addq	$0x30, %rsp
               	addq	$0x68, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x30, %rsp
               	addq	$0x68, %rsp
               	retq
