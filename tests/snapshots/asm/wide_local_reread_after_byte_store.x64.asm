
wide_local_reread_after_byte_store.x64:	file format elf64-x86-64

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

<keep>:
               	movq	%rdi, <rip> # <addr>
               	retq

<long_double_reread>:
               	subq	$0x48, %rsp
               	subq	$0x20, %rsp
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x20(%rsp)
               	movq	<rip>, %rax # <addr>
               	movq	%rax, 0x28(%rsp)
               	leaq	0x20(%rsp), %rdi
               	callq	<addr>
               	leaq	0x30(%rsp), %r9
               	movq	0x20(%rsp), %rax
               	movq	%rax, 0x30(%rsp)
               	movq	0x28(%rsp), %rax
               	movq	%rax, 0x38(%rsp)
               	xorb	$0x1, 0x29(%rsp)
               	leaq	0x40(%rsp), %rcx
               	movq	0x20(%rsp), %rdx
               	movq	%rdx, 0x40(%rsp)
               	movq	0x28(%rsp), %rdx
               	movq	%rdx, 0x48(%rsp)
               	movq	0x30(%rsp), %rdx
               	movq	%rdx, 0x50(%rsp)
               	movq	%rax, 0x58(%rsp)
               	xorb	$0x1, 0x59(%rsp)
               	movq	%rcx, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	je	<addr>
               	leaq	0x40(%rsp), %r9
               	leaq	0x50(%rsp), %rax
               	movq	%r9, %r10
               	movq	(%r10), %r11
               	movq	%r11, (%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x8(%rsp)
               	movq	%rax, %r10
               	movq	(%r10), %r11
               	movq	%r11, 0x10(%rsp)
               	movq	0x8(%r10), %r11
               	movq	%r11, 0x18(%rsp)
               	fldt	0x10(%rsp)
               	fldt	(%rsp)
               	fucompi	%st(1), %st
               	fstp	%st(0)
               	movl	$0x1, %eax
               	jp	<addr>
               	seta	%al
               	sbbl	%ecx, %ecx
               	movzbl	%al, %eax
               	orl	%ecx, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	addq	$0x20, %rsp
               	addq	$0x48, %rsp
               	retq
               	movl	$0x1, %eax
               	jmp	<addr>

<main>:
               	pushq	%rax
               	callq	<addr>
               	movslq	%eax, %rax
               	xorl	%ecx, %ecx
               	testq	%rax, %rax
               	cmoveq	%rcx, %rax
               	popq	%r11
               	retq
