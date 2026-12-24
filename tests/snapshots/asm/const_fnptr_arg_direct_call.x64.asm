
const_fnptr_arg_direct_call.x64:	file format elf64-x86-64

Disassembly of section .text:

<read_field>:
               	endbr64
               	pushq	%rbp
               	movq	%rsp, %rbp
               	subq	$0x28, %rsp
               	pushq	%r15
               	pushq	%r14
               	pushq	%rbx
               	movq	%rdx, %r15
               	leaq	-0x20(%rbp), %r14
               	xorps	%xmm14, %xmm14
               	movups	%xmm14, (%r14)
               	movups	%xmm14, 0x10(%r14)
               	movq	%rdi, -0x20(%rbp)
               	movq	%rsi, -0x18(%rbp)
               	movl	$0xa, %ebx
               	jmp	<addr>
               	subq	$0x1, %rbx
               	je	<addr>
               	addl	$0x1, (%rip)            # <addr>
		R_X86_64_PC32	nest_count-0x5
               	movb	$0x1, (%rip)            # <addr>
		R_X86_64_PC32	cache_dirty-0x5
               	movq	%r14, %rsi
               	movl	$0x1a, %edi
               	callq	<addr>
		R_X86_64_PLT32	entry_ret-0x4
               	subl	$0x1, (%rip)            # <addr>
		R_X86_64_PC32	nest_count-0x5
               	movq	%rsp, %rcx
               	callq	<addr>
		R_X86_64_PLT32	resched_thunk-0x4
               	movabsq	$-0x7ffffdfd00000000, %r11 # imm = 0x8000020300000000
               	movq	%rax, %rcx
               	cmpq	%r11, %rax
               	je	<addr>
               	movq	-0x10(%rbp), %rcx
               	movq	%rcx, (%r15)
               	popq	%rbx
               	popq	%r14
               	popq	%r15
               	leave
               	jmp	<addr>
		R_X86_64_PLT32	__x86_return_thunk-0x4
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop
               	nop

<enter_entry>:
               	endbr64
               	movq	%rdi, (%rsi)
               	movb	$0x1, (%rip)            # <addr>
		R_X86_64_PC32	cache_dirty-0x5
               	xorl	%edi, %edi
               	jmp	<addr>
		R_X86_64_PLT32	entry_saved_ret-0x4
