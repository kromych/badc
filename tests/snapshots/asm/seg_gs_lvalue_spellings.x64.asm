
seg_gs_lvalue_spellings.x64:	file format elf64-x86-64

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

<rd_direct>:
               	movl	%gs:<rip>, %eax
               	retq

<wr_direct>:
               	movl	%edi, %gs:<rip>
               	retq

<rmw_direct>:
               	movl	%gs:<rip>, %eax
               	addq	%rdi, %rax
               	movl	%eax, %gs:<rip>
               	retq

<rd_dot>:
               	movq	%gs:<rip>, %rax
               	retq

<wr_dot>:
               	movq	%rdi, %gs:<rip>
               	retq

<rd_arrow>:
               	movq	%gs:(%rdi), %rax
               	retq

<wr_arrow>:
               	leaq	0x20(%rdi), %rax
               	movq	%rsi, %gs:(%rax)
               	retq

<rd_index>:
               	movslq	%esi, %rsi
               	shlq	$0x2, %rsi
               	leaq	(%rdi,%rsi), %rax
               	movl	%gs:(%rax), %eax
               	retq

<wr_index>:
               	movslq	%esi, %rsi
               	shlq	$0x2, %rsi
               	leaq	(%rdi,%rsi), %rax
               	movl	%edx, %gs:(%rax)
               	retq

<rd_index_const>:
               	leaq	0x8(%rdi), %rax
               	movl	%gs:(%rax), %eax
               	retq

<bf_rmw>:
               	leaq	0x1c(%rdi), %rcx
               	movl	%gs:(%rcx), %eax
               	movq	%rax, %rdx
               	andq	$0x7, %rdx
               	orq	$0x5, %rdx
               	andq	$-0x8, %rax
               	orq	%rdx, %rax
               	movl	%eax, %gs:(%rcx)
               	retq

<ca_member>:
               	leaq	0x20(%rdi), %rax
               	movq	%gs:(%rax), %rcx
               	addq	%rsi, %rcx
               	movq	%rcx, %gs:(%rax)
               	retq

<copy_ptr>:
               	movq	%rdi, %rax
               	movq	%rax, <rip> # <addr>
               	retq

<main>:
               	movl	$0x28, %gs:<rip>
               	movl	$0x2a, %gs:<rip>
               	movabsq	$0x1122334455667788, %rax # imm = 0x1122334455667788
               	movq	%rax, %gs:<rip>
               	movl	$0x9e, %eax
               	movl	$0x1001, %edi           # imm = 0x1001
               	leaq	<rip>, %rsi # <addr>
               	syscall
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	xorl	%ecx, %ecx
               	movl	$0x20, %eax
               	movq	$0x7, %gs:(%rax)
               	movq	$0xc, %gs:(%rax)
               	movl	$0x10, %edx
               	movl	$0x9, %gs:(%rdx)
               	movl	$0x1c, %esi
               	movl	%gs:(%rsi), %eax
               	movq	%rax, %rdi
               	andq	$0x7, %rdi
               	orq	$0x5, %rdi
               	andq	$-0x8, %rax
               	orq	%rdi, %rax
               	movl	%eax, %gs:(%rsi)
               	movl	%gs:(%rdx), %edx
               	movq	%gs:(%rcx), %r8
               	movq	%rcx, <rip> # <addr>
               	movl	$0x9e, %eax
               	movl	$0x1001, %edi           # imm = 0x1001
               	xorl	%esi, %esi
               	syscall
               	testq	%rax, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpl	$0x9, %edx
               	jne	<addr>
               	cmpl	$0x9, %edx
               	jne	<addr>
               	testq	%r8, %r8
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpq	$0xc, %rax
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x9, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	andq	$0x7, %rax
               	cmpl	$0x5, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	sarq	$0x3, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	movl	$0x2a, %eax
               	retq
