
formatted_output_to_buffers_and_va_lists.x64:	file format elf64-x86-64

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

<format>:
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
               	movq	-0xc8(%rbp), %rsi
               	movq	-0xc0(%rbp), %rdx
               	leaq	-0x18(%rbp), %rcx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rcx
               	leave
               	retq

<say>:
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
               	leaq	-0x18(%rbp), %rax
               	leaq	-0x30(%rbp), %rcx
               	pushq	%rdx
               	movq	(%rcx), %rdx
               	movq	%rdx, (%rax)
               	movq	0x8(%rcx), %rdx
               	movq	%rdx, 0x8(%rax)
               	movq	0x10(%rcx), %rdx
               	movq	%rdx, 0x10(%rax)
               	popq	%rdx
               	movq	-0xe0(%rbp), %rdi
               	leaq	-0x30(%rbp), %rsi
               	callq	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	(%rax), %rdi
               	movq	-0xe0(%rbp), %rsi
               	leaq	-0x18(%rbp), %rdx
               	callq	<addr>
               	leaq	-0x18(%rbp), %rax
               	leaq	-0x30(%rbp), %rax
               	leave
               	retq

<main>:
               	subq	$0x58, %rsp
               	subq	$0x20, %rsp
               	leaq	0x30(%rsp), %rdi
               	leaq	<rip>, %rsi
               	movl	$0x2a, %edx
               	leaq	<rip>, %rcx
               	movl	$0x7a, %r8d
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi
               	leaq	0x30(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	movabsq	$0x2323232323232323, %rax # imm = 0x2323232323232323
               	movq	%rax, 0x30(%rsp)
               	movq	%rax, 0x38(%rsp)
               	movq	%rax, 0x40(%rsp)
               	movq	%rax, 0x48(%rsp)
               	movq	%rax, 0x50(%rsp)
               	movq	%rax, 0x58(%rsp)
               	movq	%rax, 0x60(%rsp)
               	movq	%rax, 0x68(%rsp)
               	leaq	0x30(%rsp), %rdi
               	movl	$0x5, %esi
               	leaq	<rip>, %rdx
               	movl	$0x1e240, %ecx          # imm = 0x1E240
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rsi
               	movsbq	0x35(%rsp), %rcx
               	leaq	<rip>, %rdi
               	leaq	0x30(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%edi, %edi
               	xorl	%esi, %esi
               	leaq	<rip>, %rdx
               	leaq	<rip>, %rcx
               	movb	$0x0, %al
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	0x20(%rsp), %rax
               	movabsq	$-0x2000000000000000, %rcx # imm = 0xE000000000000000
               	movq	%rcx, 0x20(%rsp)
               	movq	$0x4000, 0x28(%rsp)     # imm = 0x4000
               	movsd	<rip>, %xmm0
               	movq	$-0x5, 0x10(%rsp)
               	movq	$0x12c, 0x18(%rsp)      # imm = 0x12C
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	leaq	0x30(%rsp), %rdi
               	movl	$0x40, %esi
               	leaq	<rip>, %rdx
               	movl	$0x1, %ecx
               	leaq	<rip>, %r8
               	movl	$0x7a, %r9d
               	movb	$0x1, %al
               	callq	<addr>
               	movq	%rax, %rsi
               	leaq	<rip>, %rdi
               	leaq	0x30(%rsp), %rdx
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	leaq	<rip>, %rsi
               	movl	$0x7, %edx
               	movb	$0x0, %al
               	callq	<addr>
               	leaq	<rip>, %rdi
               	xorl	%esi, %esi
               	movb	$0x0, %al
               	callq	<addr>
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x58, %rsp
               	retq
