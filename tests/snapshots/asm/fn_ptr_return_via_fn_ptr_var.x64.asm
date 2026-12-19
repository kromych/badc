
fn_ptr_return_via_fn_ptr_var.x64:	file format elf64-x86-64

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

<g>:
               	leal	0x64(%rdi), %eax
               	retq

<h>:
               	leal	0xc8(%rdi), %eax
               	retq

<f>:
               	testl	%edi, %edi
               	je	<addr>
               	leaq	-<rip>, %rax # <addr>
               	retq
               	leaq	-<rip>, %rax # <addr>
               	jmp	<addr>

<via_param>:
               	pushq	%rax
               	pushq	%rbp
               	pushq	%rbx
               	movq	%rdi, %rbx
               	movl	$0x1, %edi
               	callq	*%rbx
               	movl	$0x3, %edi
               	callq	*%rax
               	movq	%rax, %rbp
               	xorl	%edi, %edi
               	callq	*%rbx
               	movl	$0x3, %edi
               	callq	*%rax
               	addl	%ebp, %eax
               	popq	%rbx
               	popq	%rbp
               	popq	%r11
               	retq

<main>:
               	pushq	%rax
               	xorl	%edi, %edi
               	callq	*<rip> # <addr>
               	movl	$0x3, %edi
               	callq	*%rax
               	cmpl	$0x67, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	popq	%r11
               	retq
               	movl	$0x1, %edi
               	callq	*<rip> # <addr>
               	movl	$0x3, %edi
               	callq	*%rax
               	cmpl	$0xcb, %eax
               	je	<addr>
               	movl	$0xc, %eax
               	popq	%r11
               	retq
               	movl	$0x3, %edi
               	callq	<addr>
               	cmpl	$0xcb, %eax
               	je	<addr>
               	movl	$0xd, %eax
               	popq	%r11
               	retq
               	movl	$0x3, %edi
               	callq	<addr>
               	cmpl	$0x67, %eax
               	je	<addr>
               	movl	$0xe, %eax
               	popq	%r11
               	retq
               	movl	$0x3, %edi
               	callq	<addr>
               	cmpl	$0xcb, %eax
               	je	<addr>
               	movl	$0xf, %eax
               	popq	%r11
               	retq
               	xorl	%eax, %eax
               	popq	%r11
               	retq
