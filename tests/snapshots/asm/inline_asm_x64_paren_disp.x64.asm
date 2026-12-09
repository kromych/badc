
inline_asm_x64_paren_disp.x64:	file format elf64-x86-64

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
               	subq	$0x18, %rsp
               	leaq	<rip>, %rax # <addr>
               	jmp	<addr>
               	orl	(%rax), %eax
               	addb	%al, (%rax)
               	<unknown>
               	addb	%al, (%rax)
               	addb	%cl, 0xbf98308(%rbx)
               	je	<addr>
               	movl	$0x1, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	0x4(%rax), %eax
               	cmpl	$0x16, %eax
               	je	<addr>
               	movl	$0x2, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	<rip>, %rax # <addr>
               	jmp	<addr>
               	andl	%eax, (%rax)
               	addb	%al, (%rax)
               	subb	$0x0, %al
               	addb	%al, (%rax)
               	movl	(%rax), %ecx
               	cmpl	$0x21, %ecx
               	je	<addr>
               	movl	$0x3, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	0x4(%rax), %eax
               	cmpl	$0x2c, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x18, %rsp
               	retq
               	jmp	<addr>
               	<unknown>
               	addb	%al, (%rax)
               	addb	%al, (%rdx)
               	addb	%al, (%rax)
               	leaq	-<rip>, %rax # <addr>
               	movl	(%rax), %ecx
               	cmpl	$0x37, %ecx
               	je	<addr>
               	movl	$0x5, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	0x4(%rax), %eax
               	cmpl	$0x42, %eax
               	je	<addr>
               	movl	$0x6, %eax
               	addq	$0x18, %rsp
               	retq
               	leaq	0x8(%rsp), %rax
               	leaq	<rip>, %rcx
               	movq	(%rcx), %r10
               	movq	%r10, (%rax)
               	leaq	0x8(%rsp), %r10
               	movl	0x4(%r10), %eax
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x7, %eax
               	addq	$0x18, %rsp
               	retq
               	movl	$0x2a, %eax
               	addq	$0x18, %rsp
               	retq
