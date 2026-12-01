
inline_asm_x64_sib.x64:	file format elf64-x86-64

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
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x8, %rsp
               	pushq	%rbx
               	xorl	%eax, %eax
               	leaq	<rip>, %rcx # <addr>
               	leaq	0x1000(%rax), %rdx
               	movq	%rdx, (%rcx,%rax,8)
               	leaq	0x1001(%rax), %rdx
               	movq	%rdx, 0x8(%rcx,%rax,8)
               	leaq	0x1002(%rax), %rdx
               	movq	%rdx, 0x10(%rcx,%rax,8)
               	leaq	0x1003(%rax), %rdx
               	movq	%rdx, 0x18(%rcx,%rax,8)
               	addq	$0x4, %rax
               	cmpl	$0x40, %eax
               	jl	<addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x5, %r11d
               	movq	(%r10,%r11,8), %rax
               	cmpq	$0x1005, %rax           # imm = 0x1005
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	leave
               	retq
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x5, %r11d
               	movq	0x10(%r10,%r11,8), %rax
               	cmpq	$0x1007, %rax           # imm = 0x1007
               	je	<addr>
               	movl	$0x2, %eax
               	popq	%rbx
               	leave
               	retq
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x18, %r11d
               	movq	(%r10,%r11), %rax
               	cmpq	$0x1003, %rax           # imm = 0x1003
               	je	<addr>
               	movl	$0x3, %eax
               	popq	%rbx
               	leave
               	retq
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x2, %r11d
               	movl	(%r10,%r11,4), %eax
               	cmpq	$0x1001, %rax           # imm = 0x1001
               	je	<addr>
               	movl	$0x4, %eax
               	popq	%rbx
               	leave
               	retq
               	leaq	<rip>, %rax # <addr>
               	movl	$0x4, %ebx
               	movl	$0xf00d, %ecx           # imm = 0xF00D
               	movq	%rcx, 0x8(%rax,%rbx,2)
               	movq	<rip>, %rax # <addr>
               	cmpq	$0xf00d, %rax           # imm = 0xF00D
               	je	<addr>
               	movl	$0x5, %eax
               	popq	%rbx
               	leave
               	retq
               	leaq	<rip>, %rax # <addr>
               	leaq	<rip>, %r10 # <addr>
               	movl	$0x3, %r11d
               	leaq	0x8(%r10,%r11,8), %rcx
               	addq	$0x20, %rax
               	cmpq	%rax, %rcx
               	je	<addr>
               	movl	$0x6, %eax
               	popq	%rbx
               	leave
               	retq
               	movl	$0x2a, %eax
               	popq	%rbx
               	leave
               	retq
